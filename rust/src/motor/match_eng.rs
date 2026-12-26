use super::*;

/// Looks through side `lado`'s players in grid cell group `grupo`: in mode 2 it only counts the able ones; otherwise it
/// asks each one to try to intercept the ball and, at the first success, clears engine +0x1a5/+0x1a6 and returns 1.
/// Returns the count (mode 2) or 0.
pub(crate) unsafe extern "thiscall" fn search_on_side(this: usize, side: i8, group: usize, a3: u32, a4: u32, a5: u32, a6: u32, mode: i8) -> u8 {
    search_cell_side_with(Engine(this), side, group, a3, a4, a5, a6, mode, &mut |p, w, x, y, z| exe::match_player_try_intercept_ball(p, w, x, y, z))
}

/// search_on_side with an injected callback: walks the side's player list in a grid cell group (+0x58 count); mode 2
/// only counts able players, else calls f on each until one succeeds, then clears engine +0x1a5/+0x1a6 and returns 1.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn search_cell_side_with(
    this: Engine, side: i8, group: usize, a3: u32, a4: u32, a5: u32, a6: u32, mode: i8,
    f: &mut dyn FnMut(usize, u32, u32, u32, u32) -> u8,
) -> u8 {
    let cell = GridCell(group);
    let mut count = 0u8;
    let mut i = 0;
    while i < *cell.count(side) {
        let Some(p) = cell.occupant(side, i) else {
            i += 1;
            continue;
        };
        if p.busy() <= 1 && p.position() >= 0 {
            if mode == 2 {
                count = count.wrapping_add(1);
            } else if f(p.addr(), a4, a5, a3, a6) != 0 {
                write_u8(this.addr() + engine::SIDE_PLAYED_BALL + 1, 0);
                write_u8(this.addr() + engine::SIDE_PLAYED_BALL, 0);
                return 1;
            }
        }
        i += 1;
    }
    count
}

/// Is player `j` in position to reach cell (b, c) inside the opponents' penalty area (by his side)? Coordinate-band
/// checks and finally the distance table value (12 x 9 floats at 0xa15e44; 1000 outside) must exceed 1.5. Returns 1 or
/// 0.
pub(crate) unsafe extern "stdcall" fn reaches(j: usize, b: i8, c: i8) -> u8 {
    let j = MatchPlayer(j);
    let s = side_of_player(j);
    let band_c = if s == 0 { 10..=11 } else { 0..=1 };
    if !(2..=6).contains(&b) || !band_c.contains(&c) {
        return 0;
    }
    let x = j.cell_x();
    if x == 4 {
        return 0;
    }
    let y = j.cell_y();
    let middle = x < 6 && x > 2;
    if s == 0 {
        if (middle && c < y) || y < 9 {
            return 0;
        }
    } else if (middle && c > y) || y > 2 {
        return 0;
    }
    if b <= 2 || b >= 6 || (x as i32 - b as i32).abs() <= 1 {
        return 0;
    }
    let col = (b as i32 - x as i32).abs() as i8;
    let row = (c as i32 - y as i32).abs() as i8;
    let v = if (0..=8).contains(&col) && (0..=11).contains(&row) {
        read_f32(G_CELL_DISTANCE_TABLE + 4 * (row as usize * 9 + col as usize))
    } else {
        read_f32(rdata::F32_1000)
    };
    (v as f64 > read_f64(rdata::F64_1_5)) as u8
}

/// Codigos de lance que `exe::match_player_choose_kicking_foot` ignora (devolve 2).
pub(crate) const IGNORED_MOVES: [i16; 11] = [0x5b, 0x5c, 0x3d, 0x36, 0x34, 0x37, 0x5a, 0x33, 0x35, 0x39, 3];

/// Classifies a move by the angle between the player's facing direction (+0x19a) and the target cell: within the
/// tolerance 90 - (18 x `forca` - +0xe5) it returns the player's byte +0x2c; outside it returns 0 or 1 by side and
/// writes into `saida` a penalty of (20 - attribute) x 12 using the person's attribute +0x30 or +0x3b. Some move codes
/// are ignored and return 2.
pub(crate) unsafe extern "thiscall" fn classify_move(this: usize, code: i16, a: i8, b: i8, c: i8, d: i8, strength: f32, out: *mut u16) -> u8 {
    let this = MatchPlayer(this);
    *out = 0;
    if IGNORED_MOVES.contains(&code) {
        return 2;
    }
    let dx = exe::cm3_match_engine_get_direction_between_cells(this.engine(), a, b, c, d).wrapping_sub(this.facing() as u16) as i16;
    let sign: i16 = if dx >= 0 { 1 } else { -1 };
    let mut ang = sign.wrapping_mul(dx);
    if ang > 0xb4 {
        ang = (0x168i32 - ang as i32) as i16;
    }
    let signed = sign.wrapping_mul(ang);
    let tol = ftol(read_f32(rdata::F32_90) as f64 - (strength as f64 * read_f32(rdata::F32_18) as f64 - this.technique() as f64));
    let (lim, menos) = (tol as i16, (tol.wrapping_neg()) as i16);
    let person = this.player();
    let (r, attr) = if signed > lim {
        (0, person.left_foot())
    } else if signed < menos {
        (1, person.right_foot())
    } else {
        return this.preferred_foot() as u8;
    };
    *out = ((0x14i16.wrapping_sub(attr as i16)).wrapping_mul(12)) as u16;
    r
}

/// Counts the players of the attacking side in grid cell (x, y) through the exe's search_on_side
/// (FN_CM3_MATCH_ENGINE_TRY_CELL_INTERCEPTION) in mode 2.
pub(crate) unsafe fn count_players_in_cell(engine: Engine, x: i8, y: i8, value: f32) -> u8 {
    let group = engine.cell(x as i8, y as i8).addr();
    let side = (engine.possession_side() == 0) as i8;
    exe::cm3_match_engine_try_cell_interception(engine, side, group, value.to_bits(), u32::MAX, u32::MAX, u32::MAX, 2)
}

/// Distance from the 12x9 float table at 0xa15e44 for (|dx|, |dy|); 1000.0 outside the table.
pub(crate) unsafe fn grid_distance_or_1000(dx: i32, dy: i32) -> f32 {
    let (col, lin) = (dx.abs() as i8, dy.abs() as i8);
    if (0..=8).contains(&col) && (0..=11).contains(&lin) {
        read_f32(G_CELL_DISTANCE_TABLE + 4 * (lin as usize * 9 + col as usize))
    } else {
        f32::from_bits(0x447a0000)
    }
}

/// Counts the players standing on the grid cells along the line from (x1, y1) to (x2, y2) (Bresenham-style walk on the
/// 9 x 12 grid, stopping at the first cell off the pitch). Returns the count as a byte.
pub(crate) unsafe extern "thiscall" fn players_in_line(this: usize, x1: i8, y1: i8, x2: i8, y2: i8) -> u8 {
    walk_line_cells(x1, y1, x2, y2, false, 8, &|x, y, v| count_players_in_cell(Engine(this), x, y, v))
}

/// Match engine: counts the opponents that may block a shot along the line of cells (x1, y1)-(x2, y2), both ends
/// included on straight lines (cell check `exe::cm3_match_engine_try_cell_shot_block` in mode 2). Returns the count.
pub(crate) unsafe extern "thiscall" fn players_on_path(this: usize, x1: i8, y1: i8, x2: i8, y2: i8) -> u8 {
    let this = Engine(this);
    let side = (this.possession_side() == 0) as i8;
    walk_line_cells(x1, y1, x2, y2, true, 11, &|x, y, v| {
        let group = this.cell(x as i8, y as i8).addr();
        exe::cm3_match_engine_try_cell_shot_block(this, side, group, v.to_bits(), 0, 2, 6, 0)
    })
}

/// Walks the grid cells on the line (x1,y1)-(x2,y2) as `exe::cm3_match_engine_count_interceptors_on_line`/0x6cc070 do (straight lines and Bresenham diagonals),
/// summing `contar` for each cell; stops at the pitch edge.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn walk_line_cells(x1: i8, y1: i8, x2: i8, y2: i8, until_end: bool, x_horizontal: i8, count: &dyn Fn(i8, i8, f32) -> u8) -> u8 {
    let dx = (x2 as i32 - x1 as i32).abs() as i8;
    let dy = (y2 as i32 - y1 as i32).abs() as i8;
    let away = |x: i8, y: i8| !(0..=8).contains(&x) || !(0..=11).contains(&y);
    let mut n = 0u8;
    if dx == 0 {
        let (inicio, fim) = if y1 > y2 { (y2, y1) } else { (y1, y2) };
        let mut y = inicio;
        while y < fim || (until_end && y == fim) {
            if away(x1, y) {
                return n;
            }
            n = n.wrapping_add(count(x1, y, (y as i32 - inicio as i32) as f32));
            y = y.wrapping_add(1);
        }
        return n;
    }
    if dy == 0 {
        let (inicio, fim) = if x1 > x2 { (x2, x1) } else { (x1, x2) };
        let mut x = inicio;
        while x < fim || (until_end && x == fim) {
            if !(0..=x_horizontal).contains(&x) || !(0..=11).contains(&y1) {
                return n;
            }
            n = n.wrapping_add(count(x, y1, (x as i32 - inicio as i32) as f32));
            x = x.wrapping_add(1);
        }
        return n;
    }
    // diagonals: the points swap when the main axis comes reversed
    let ingreme = dx < dy;
    let swap = if ingreme { y1 > y2 } else { x1 > x2 };
    let (xa, ya, xb, yb) = if swap { (x2, y2, x1, y1) } else { (x1, y1, x2, y2) };
    let mut error: i8 = 0;
    if !ingreme {
        let step_towards: i8 = if yb as i32 - ya as i32 >= 0 { 1 } else { -1 };
        let mut y = ya;
        let mut x = xa;
        loop {
            if error >= dx {
                error = error.wrapping_sub(dx);
                y = y.wrapping_add(step_towards);
            }
            if away(x, y) {
                return n;
            }
            n = n.wrapping_add(count(x, y, grid_distance_or_1000(x as i32 - xa as i32, y as i32 - ya as i32)));
            error = error.wrapping_add(dy);
            x = x.wrapping_add(1);
            if x > xb {
                return n;
            }
        }
    }
    let step_towards: i8 = if xb as i32 - xa as i32 >= 0 { 1 } else { -1 };
    let mut x = xa;
    let mut y = ya;
    loop {
        if error >= dy {
            error = error.wrapping_sub(dy);
            x = x.wrapping_add(step_towards);
        }
        if away(x, y) {
            return n;
        }
        n = n.wrapping_add(count(x, y, grid_distance_or_1000(x as i32 - xa as i32, y as i32 - ya as i32)));
        error = error.wrapping_add(dx);
        y = y.wrapping_add(1);
        if y > yb {
            return n;
        }
    }
}

/// Can the match player play the ball to cell (a, b) with his current facing (+0x19a)? 1 if already facing the target
/// exactly; otherwise the angle must be within a tolerance (75, or with `calcular` one computed from his skill +0x10b,
/// `forca`, distance and `ajuste`, clamped to 30..=135). With `saida`, writes how many opponents are on the line and
/// returns 1 only if +0x10b beats random(count^2).
pub(crate) unsafe extern "thiscall" fn can_play(this: usize, a: i8, b: i8, calcular: i8, strength: f32, adjust: f32, out: *mut u8) -> u8 {
    let this = MatchPlayer(this);
    let target = *((GLOBAL_TABLE as isize + 2 * (a.wrapping_sub(this.cell_x()) as isize * 24 + b.wrapping_sub(this.cell_y()) as isize)) as *const i16);
    let dir = this.facing();
    if dir == target {
        return 1;
    }
    let tolerancia: i16 = if calcular == 0 {
        0x4b
    } else {
        let f: unsafe extern "stdcall" fn(usize, i8, i8) -> u8 = core::mem::transmute(FN_CAN_RUN_INTO_CENTRAL_BOX);
        let v = this.moment_vision() as i32;
        let (base, k) = if f(this.addr(), a, b) != 0 { (v * 4, 0x96d7b0) } else { (v * 5, 0x96d664) };
        let t1 = ftol((base as f64 + strength as f64 * read_f32(rdata::F32_10) as f64) + read_f32(k) as f64);
        let d = distance_table_cell(this.cell_y() as i32 - b as i32, this.cell_x() as i32 - a as i32);
        let t2 = ftol((d as f64 - adjust as f64) * read_f32(rdata::F32_20) as f64 - read_f32(rdata::F32_50) as f64);
        let t = t1.wrapping_sub(t2) as i16;
        t.clamp(0x1e, 0x87)
    };
    let mut ang = (dir as i32 - target as i32).abs();
    if ang as i16 > 0xb4 {
        ang = 0x168 - ang;
    }
    if ang as i16 >= tolerancia {
        return 0;
    }
    if out.is_null() {
        return 1;
    }
    let f: unsafe extern "thiscall" fn(usize, i8, i8, i8, i8) -> u8 = core::mem::transmute(FN_CM3_MATCH_ENGINE_COUNT_INTERCEPTORS_ON_LINE);
    let c = f(this.engine().addr(), this.cell_x(), this.cell_y(), a, b);
    *out = c;
    let c = c as i8 as i32;
    (this.moment_vision() as i32 >= random(c * c)) as u8
}

/// goal line and columns 3..5; otherwise `exe::match_player_is_cell_in_view` facing the middle of the goal, with no calculation and no output
/// (does not draw)
/// Original: `in_the_box` (0x6f4650, thiscall, `al`).
pub(crate) unsafe extern "thiscall" fn in_the_box(this: usize) -> u8 {
    let this = MatchPlayer(this);
    let row: i8 = if side_of_player(this) == 0 { 0xb } else { 0 };
    if this.cell_y() == row && (3..=5).contains(&this.cell_x()) {
        return 1;
    }
    exe::match_player_is_cell_in_view(this, 4, row, 0, 0.0, 0.0, core::ptr::null_mut())
}

/// the moment's attributes (`match_player::MOMENT_PACE` to `match_player::MOMENT_WORK_RATE`), several "best of two
/// draws"; 15 draws in the original's order
/// Original: `draw_moment` (0x6f44a0, thiscall).
pub(crate) unsafe extern "thiscall" fn draw_moment(this: usize) {
    let this = MatchPlayer(this);
    let write = |o: usize, v: i32| write_u8(this.addr() + o, v as u8);
    let best_of_two = |n: i32| {
        let a = random(n);
        let b = random(n);
        if b > a { b } else { a }
    };
    let base = ftol(this.stamina() as f64 * read_f32(rdata::F32_0_002499999944) as f64) as i16 as i32;
    write(match_player::MOMENT_PACE, best_of_two(base + (this.base_pace() as i32) - 0x19));
    write(match_player::MOMENT_POSITIONING, best_of_two(this.base_positioning() as i32));
    write(match_player::MOMENT_MOVEMENT, random(this.base_movement() as i32));
    write(match_player::MOMENT_MARKING, random(this.base_marking() as i32));
    write(match_player::MOMENT_FLAIR, random(this.base_flair() as i32));
    write(match_player::MOMENT_VISION, best_of_two(this.base_vision() as i32));
    write(match_player::MOMENT_DECISIONS, best_of_two(this.base_decisions() as i32));
    write(match_player::MOMENT_ANTICIPATION, random(this.base_anticipation() as i32));
    write(match_player::MOMENT_WORK_RATE, random(this.base_work_rate() as i32));
    write(match_player::MOMENT_AGILITY, random(this.base_agility() as i32));
}

/// Reads the u16 position-table entry [engine + 0x8ebc + 4 x side][position] for player p, without range check.
pub(crate) unsafe fn position_table_entry(engine: usize, p: usize, position: i8) -> u16 {
    let t = *((engine as isize + (engine::POSITION_TABLE as isize) + 4 * side_of_player(MatchPlayer(p)) as isize) as *const usize) as *const u16;
    *t.offset(position as isize)
}

/// Match engine: keeps track of each side's player in position 1 (the goalkeeper) at `engine::GOALKEEPER` / `engine::GOALKEEPER_SIDE1`: drops one who
/// left the pitch, otherwise finds the first player whose position role is 1, or else promotes the first active player,
/// swapping with the reserve who held position 1. Returns the one for side `lado_pedido`.
pub(crate) unsafe extern "thiscall" fn hold_position_one(this: usize, side_request: i8) -> usize {
    for (campo, side) in [(0xf59eusize, 0i8), (0xf5a2, 1)] {
        let stored = (this + campo) as *mut usize;
        if *stored != 0 && read_i8(*stored + match_player::POSITION) < 0 {
            *stored = 0;
        }
        if *stored != 0 {
            continue;
        }
        let mut reserve = 0usize;
        for k in 0..20 {
            let p = Engine(this).player(side, k).addr();
            let pos = read_i8(p + match_player::POSITION);
            if *stored == 0 && (0..=10).contains(&pos) && position_table_entry(this, p, pos) == 1 {
                *stored = p;
            }
            let r = read_i8(p + match_player::PREVIOUS_POSITION);
            if (0..=10).contains(&r) && position_table_entry(this, p, r) == 1 && read_i8(p + match_player::POSITION) == -2 && read_i8(p + match_player::MINUTE_OFF) == -1 {
                reserve = p;
            }
        }
        if *stored != 0 {
            continue;
        }
        let Some(p) = (0..20).map(|k| Engine(this).player(side, k).addr()).find(|&p| read_i8(p + match_player::POSITION) >= 0) else { continue };
        let mut new = 0i8;
        if reserve != 0 {
            new = read_i8(reserve + match_player::PREVIOUS_POSITION);
            write_i8(reserve + match_player::PREVIOUS_POSITION, read_i8(p + match_player::POSITION));
        }
        *stored = p;
        if position_table_entry(this, p, new) == 1 {
            write_i8(p + match_player::POSITION, new);
        }
    }
    read_usize(this + if side_request == 1 { 0xf5a2 } else { 0xf59e })
}

/// Match engine: tells whether player `j` has a clear path forward: 0 if his cell is marked by the opponents (unless
/// `ignorar_casa`) or an active opposing outfield player ahead of him is in the same column; otherwise 1.
pub(crate) unsafe extern "thiscall" fn clear_path(this: usize, j: usize, ignore_home: i8) -> u8 {
    let j = MatchPlayer(j);
    let s = side_of_player(j);
    let other = (s == 0) as isize;
    let (x, y) = (j.cell_x(), j.cell_y());
    if ignore_home == 0 && read_u8(Engine(this).cell(x as i8, y as i8).addr() + grid_cell::OCCUPANT_COUNT + other as usize) != 0 {
        return 0;
    }
    for k in 0..20 {
        let p = Engine(this).player(other as i8, k);
        if p.position() < 0 || exe::match_player_get_position(p) == 1 {
            continue;
        }
        let front = if s == 1 { y > p.cell_y() } else { s == 0 && y < p.cell_y() };
        let px = p.cell_x() as i32;
        if front && x as i32 + 1 > px && (x as i32 - 1) < px {
            return 0;
        }
    }
    1
}

/// Returns 1 if there is free space in the row ahead of player `j` (towards his attack), checking the opposing side's
/// occupancy grids: diagonal x + 1, then x - 1, then straight ahead; 0 when the row ahead is off the pitch or all
/// taken.
pub(crate) unsafe extern "thiscall" fn space_ahead(this: usize, j: usize) -> u8 {
    let j = MatchPlayer(j);
    let x = j.cell_x();
    let other = (side_of_player(j) == 0) as isize;
    let y = if side_of_player(j) == 1 {
        let y = j.cell_y().wrapping_sub(1);
        if y < 0 {
            return 0;
        }
        y
    } else {
        let y = j.cell_y().wrapping_add(1);
        if y > 0xb {
            return 0;
        }
        y
    };
    // the side's occupant count of cell (x + dx, y)
    let home = |dx: i8| *(((Engine(this).cell(x as i8 + dx, y as i8).addr() + grid_cell::OCCUPANT_COUNT) as isize + other) as *const u8);
    if x < 8 && home(1) == 0 {
        return 1;
    }
    if x > 0 && home(-1) == 0 {
        return 1;
    }
    (home(0) == 0) as u8
}

/// Returns 1 if column `v` is outside 2..=6 (outside the penalty-area width).
pub(crate) unsafe extern "stdcall" fn off_centre(v: i8) -> u8 {
    !(2..=6).contains(&v) as u8
}

/// Counts the active players of side `lado_b` beyond grid row `y` (side 1: row lower than y; side 0: higher; other
/// sides: none), optionally skipping the player stored at engine `engine::BALL_HOLDER`. Returns the count.
pub(crate) unsafe extern "thiscall" fn beyond_the_line(this: usize, y: i8, side_b: i8, without_stored: i8) -> u8 {
    let this = Engine(this);
    let mut n = 0u8;
    for k in 0..20 {
        let p = this.player(side_b, k);
        if p.position() < 0 || (without_stored != 0 && p == this.ball_holder()) {
            continue;
        }
        let py = p.cell_y();
        if (side_b == 1 && py < y) || (side_b == 0 && py > y) {
            n = n.wrapping_add(1);
        }
    }
    n
}

/// Grid distance between cells (a, b) and (c, d) from the distance table; 1000 when the offset falls outside the table.
pub(crate) unsafe extern "stdcall" fn distance_between(a: i8, b: i8, c: i8, d: i8) -> f32 {
    grid_distance_or_1000(a as i32 - c as i32, b as i32 - d as i32)
}

/// Bytes of one match player in the engine's player block.
pub(crate) const MATCH_PLAYER_SIZE: usize = 0x1be;
/// Bytes of one side's 20 match players (`engine::PLAYERS_SIDE1 - engine::PLAYERS`).
pub(crate) const MATCH_SIDE_SIZE: usize = 20 * MATCH_PLAYER_SIZE;

impl Engine {
    /// Match player k (0..20) of side `side` (0 home, 1 away): engine + `engine::PLAYERS` + 8920 x side + 0x1be x k.
    /// Negative k or side wrap like the original's signed arithmetic.
    pub(crate) fn player(self, side: i8, k: usize) -> MatchPlayer {
        MatchPlayer(
            (self.0 + engine::PLAYERS)
                .wrapping_add((side as isize as usize).wrapping_mul(MATCH_SIDE_SIZE))
                .wrapping_add(k.wrapping_mul(MATCH_PLAYER_SIZE)),
        )
    }
}

/// Calls MATCH_PLAYER::get_position (FN_MATCH_PLAYER_GET_POSITION) for player p.
pub(crate) unsafe fn match_player_position(p: MatchPlayer) -> u16 {
    exe::match_player_get_position(p)
}

/// Calls MATCH_PLAYER distance_to_cell (FN_MATCH_PLAYER_DISTANCE_TO_CELL) for player p and cell (a, b).
pub(crate) unsafe fn match_player_distance_to_cell(p: usize, a: i8, b: i8) -> f32 {
    exe::match_player_distance_to_cell(p, a, b)
}

/// Counts the side's active players (position +0x19 >= 0) among its 20, stores the count in engine byte +4 + side and
/// returns it.
pub(crate) unsafe extern "thiscall" fn count_active(this: usize, side_b: i8) -> u8 {
    let n = (0..20).filter(|&k| read_i8(Engine(this).player(side_b, k).addr() + match_player::POSITION) >= 0).count() as u8;
    *((this as isize + 4 + side_b as isize) as *mut u8) = n;
    n
}

/// Returns 1 for certain match-event codes (37, 42..=50, 96, 97), following the original switch tables read from the
/// exe, else 0.
pub(crate) unsafe extern "stdcall" fn special_code(code: i8) -> u8 {
    let i = code as i32 - 0x25;
    if !(0..=0x3c).contains(&i) {
        return 0;
    }
    let case = read_u8(0x6cb680 + i as usize) as usize;
    (read_u32(0x6cb678 + 4 * case) == 0x6cb66c) as u8
}

/// Is player `j` behind the stored extreme player of his side (`this` = match engine)? Side 0: his y (+0x103) <= the y
/// of the stored lowest player (`engine::LOWEST_Y_PLAYER`; 12 without one); side 1: y >= the y of the stored highest (`engine::LOWEST_Y_PLAYER_SIDE1`; -1 without
/// one). Returns 1 or 0.
pub(crate) unsafe extern "thiscall" fn behind_the_extreme(this: usize, j: usize) -> u8 {
    let this = Engine(this);
    let j = MatchPlayer(j);
    let y = j.cell_y();
    if side_of_player(j) == 0 {
        let p = this.lowest_y_player();
        (y <= if p != 0 { read_i8(p + match_player::CELL_Y) } else { 0xc }) as u8
    } else {
        let p = this.lowest_y_player_side1();
        (y >= if p != 0 { read_i8(p + match_player::CELL_Y) } else { -1 }) as u8
    }
}

/// `*[engine::MATCH] == −2`
/// Original: `no_match` (0x6d4280, thiscall, `al`).
pub(crate) unsafe extern "thiscall" fn no_match(this: usize) -> u8 {
    let this = Engine(this);
    (**((this.addr() + engine::MATCH) as *const *const i32) == -2) as u8
}

/// Match engine: decides whether side `lado_b`'s penalty area is under pressure: sums the opponents in the six rows
/// nearest its goal (closer rows weigh 6..1) and sets engine flag +6 + side when the sum exceeds random(15) + 30.
pub(crate) unsafe extern "thiscall" fn pressure_in_box(this: usize, side_b: i8) {
    let mark = (this as isize + 6 + side_b as isize) as *mut u8;
    *mark = 0;
    let mut sum: i32 = 0;
    let cell = |base: usize, column: usize| read_i8(base + column * 0x438) as i16 as i32;
    if side_b == 0 {
        for row in (0..=5i32).rev() {
            let base = this + engine::GRID + 0x21b - (5 - row) as usize * 0x5a;
            for c in 0..9 {
                sum = sum.wrapping_add((cell(base, c) * (6 - row)) as i16 as i32);
            }
        }
    } else {
        for row in 6..12i32 {
            let base = this + engine::GRID + 0x274 + (row - 6) as usize * 0x5a;
            for c in 0..9 {
                sum = sum.wrapping_add((cell(base, c) * (row - 5)) as i16 as i32);
            }
        }
    }
    let limit = random(0xf) + 0x1e;
    if sum as i16 as i32 > limit {
        *mark = 1;
    }
}

/// Is player `j` the closest of his available team-mates (active, not himself, +0x2b = 0) to cell (a, b)? Returns 0 if
/// anyone is strictly closer (or equally close when `j` is the goalkeeper), 1 otherwise; an outfield player already on
/// the cell returns 1 at once.
pub(crate) unsafe extern "thiscall" fn nearest_to_point(this: usize, j: usize, a: i8, b: i8) -> u8 {
    let d = match_player_distance_to_cell(j, a, b);
    let zero = read_f64(rdata::F64_0);
    if (d as f64 == zero || (d as f64).is_nan()) && match_player_position(MatchPlayer(j)) != 1 {
        return 1;
    }
    let s = side_of_player(MatchPlayer(j));
    for k in 0..20 {
        let p = Engine(this).player(s, k);
        if p.position() < 0 || p.addr() == j || p.busy() != 0 {
            continue;
        }
        let dp = match_player_distance_to_cell(p.addr(), a, b);
        if !(dp >= d) {
            return 0; // C0: less than or unordered
        }
        if match_player_position(MatchPlayer(j)) == 1 && (dp == d || dp.is_nan()) {
            return 0;
        }
    }
    1
}

/// Pressure of side `lado_b` on cell (a, b): each active outfield player (only free ones, +0x2b = 0, unless `todos`)
/// adds 3 when on the cell and 1 when within distance 1.5. Returns the total.
pub(crate) unsafe extern "thiscall" fn pressure_at_point(this: usize, side_b: i8, a: i8, b: i8, all: i8) -> u8 {
    let mut n = 0u8;
    for k in 0..20 {
        let p = Engine(this).player(side_b, k);
        if p.position() < 0 || match_player_position(p) == 1 || (all == 0 && p.busy() != 0) {
            continue;
        }
        let d = match_player_distance_to_cell(p.addr(), a, b) as f64;
        if d == read_f64(rdata::F64_0) || d.is_nan() {
            n = n.wrapping_add(3);
        } else if !(d > read_f64(rdata::F64_1_5)) {
            n = n.wrapping_add(1);
        }
    }
    n
}

/// Match engine: the smallest distance from cell (a, b) to an active outfield player of side `lado_b` (skipping those
/// with +0x2b set unless `todos`), starting from 5000; 0 if one of them is on that cell.
pub(crate) unsafe extern "thiscall" fn smallest_distance(this: usize, side_b: i8, a: i8, b: i8, all: i8) -> f32 {
    let mut smaller = f32::from_bits(0x459c4000);
    for k in 0..20 {
        let p = Engine(this).player(side_b, k);
        if p.position() < 0 || match_player_position(p) & 1 != 0 || (all == 0 && p.busy() != 0) {
            continue;
        }
        let d = match_player_distance_to_cell(p.addr(), a, b);
        if d as f64 == read_f64(rdata::F64_0) || d.is_nan() {
            return read_f32(rdata::F32_0);
        }
        if d < smaller {
            smaller = d;
        }
    }
    smaller
}

/// O que cada bit do papel faz com o delta: nada (pula o jogador), soma ftol(delta x fator) ou soma o delta.
#[derive(Clone, Copy)]
pub(crate) enum RoleBitEffect {
    Pula,
    Fator(usize),
    Inteiro,
    /// delta + delta (fadd st0, st0)
    Dobro,
}

/// Adds a share of `delta` to the disposition word (+0x35) of each active player of a side, chosen by the first role
/// bit of the player's position (Skip, Factor, Whole, Double).
pub(crate) unsafe fn spread_disposition_delta(this: usize, side_b: i8, delta: i16, partes: [RoleBitEffect; 7]) {
    for k in 0..20 {
        let p = Engine(this).player(side_b, k);
        if p.position() < 0 {
            continue;
        }
        let role = match_player_position(p) as u8;
        let Some(i) = (0..7).find(|&i| role & (1 << i) != 0) else { continue };
        let w = (p.addr() + match_player::MATCH_RATING) as *mut i16;
        match partes[i] {
            RoleBitEffect::Pula => {}
            RoleBitEffect::Fator(k) => *w = (*w).wrapping_add(ftol(delta as f64 * read_f64(k)) as i16),
            RoleBitEffect::Inteiro => *w = (*w).wrapping_add(delta),
            RoleBitEffect::Dobro => *w = (*w).wrapping_add(ftol(delta as f64 + delta as f64) as i16),
        }
    }
}

/// Spreads a disposition change `delta` over side `lado_b`'s active players (word +0x35), with a share factor per role
/// from the first table; the goalkeeper is skipped.
pub(crate) unsafe extern "thiscall" fn split_a(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    spread_disposition_delta(this, side_b, delta, [Pula, Fator(0x968918), Fator(0x968f20), Fator(0x96d328), Fator(0x969040), Fator(0x968978), Fator(0x968f88)]);
}

/// Match engine: spreads `delta` over the disposition (+0x35) of side `lado_b`'s active players, with a factor per role
/// (the role 4 players get the whole delta).
pub(crate) unsafe extern "thiscall" fn split_b(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    spread_disposition_delta(this, side_b, delta, [Fator(0x96d330), Fator(0x9689b8), Inteiro, Fator(0x969520), Fator(0x968e00), Fator(0x968f20), Fator(0x967888)]);
}

/// Spreads a disposition change `delta` over the side's active players (word +0x35) using the third table of role
/// factors.
pub(crate) unsafe extern "thiscall" fn split_c(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    spread_disposition_delta(this, side_b, delta, [Fator(0x96d330), Fator(0x968968), Fator(0x968968), Fator(0x968968), Fator(0x968968), Fator(0x969510), Fator(0x968918)]);
}

/// Match engine: picks a player of side `argumento` (index 0..19, -1 if none) by a draw weighted by role: random(25) x
/// a factor (0.1 for defenders, 0.2, 0.5, 0.75, 1.0 or 1.05 for forwards), skipping goalkeepers and players off the
/// pitch; ties keep the first. Like the original, a player with no role bit reuses the previous factor (the first one
/// comes from the raw argument bits).
pub(crate) unsafe extern "thiscall" fn choose_by_role(this: usize, argument: u32) -> u8 {
    let side_b = argument as i8;
    let mut factor = f32::from_bits(argument);
    let mut best = 0.0f32;
    let mut chosen: i8 = -1;
    for k in 0..20u8 {
        let p = Engine(this).player(side_b, k as usize);
        if p.position() < 0 {
            continue;
        }
        let role = match_player_position(p);
        if role & 1 != 0 {
            continue;
        }
        let bits: u32 = if role & 2 != 0 || role & 4 != 0 {
            0x3dcccccd
        } else if role & 8 != 0 {
            0x3e4ccccd
        } else if role & 0x10 != 0 {
            0x3f000000
        } else if role & 0x20 != 0 {
            0x3f400000
        } else if role & 0x40 != 0 {
            if role & 0x700 != 0 { 0x3f866666 } else { 0x3f800000 }
        } else {
            factor.to_bits()
        };
        factor = f32::from_bits(bits);
        let v = random(0x19) as f64 * factor as f64;
        if chosen == -1 || v > best as f64 {
            best = v as f32;
            chosen = k as i8;
        }
    }
    chosen as u8
}

/// Spreads a disposition change `delta` over the active players of side `lado_b` by role (goalkeeper skipped; fourth
/// factor table).
pub(crate) unsafe extern "thiscall" fn split_d(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    let f = Fator(0x969040);
    spread_disposition_delta(this, side_b, delta, [Pula, f, f, f, f, f, Fator(0x968940)]);
}

/// Spreads a disposition change `delta` over side `lado_b`'s active players (word +0x35), with a share factor per role
/// from the fifth table; the goalkeeper is skipped.
pub(crate) unsafe extern "thiscall" fn split_e(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    spread_disposition_delta(this, side_b, delta, [Pula, Fator(0x967880), Fator(0x967880), Fator(0x96d340), Fator(0x96d338), Fator(0x9689d0), Fator(0x968940)]);
}

/// Match engine: spreads `delta` over the disposition (+0x35) of side `lado_b`'s active players, with a factor per role
/// (the role 1 players get double).
pub(crate) unsafe extern "thiscall" fn split_f(this: usize, side_b: i8, delta: i16) {
    use RoleBitEffect::*;
    spread_disposition_delta(this, side_b, delta, [Dobro, Fator(0x9689e0), Fator(0x968918), Fator(0x968f20), Fator(0x967888), Fator(0x968a98), Fator(0x968a98)]);
}

/// Match engine: records the current move (code, player, other player and six flag bytes at `engine::PENDING_PLAY_KIND`..`engine::PENDING_PLAY_SERIOUS`) unless a
/// move with a player is already recorded.
pub(crate) unsafe extern "thiscall" fn record_move(this: usize, code: u16, player: u32, other: u32, b4769: u8, b475a: u8, b475b: u8, b475c: u8, b475d: u8, b475e: u8) {
    let this = Engine(this);
    if (this.pending_play_offender().addr() as u32) != 0 {
        return;
    }
    this.set_pending_play_code(code);
    this.set_pending_play_offender(MatchPlayer((player) as usize));
    this.set_pending_play_victim((other) as usize);
    for (o, v) in [(0x4769, b4769), (0x475a, b475a), (0x475b, b475b), (0x475c, b475c), (0x475d, b475d), (0x475e, b475e)] {
        write_u8(this.addr() + o, v);
    }
}

/// Removes pointer `alvo` from the player's list (+0x1ae, count at +0x101) by moving the last item into its place;
/// returns the new count (the old count if not found, 0 if the list is empty).
pub(crate) unsafe extern "thiscall" fn remove_from_list(this: usize, target: usize) -> u8 {
    let this = MatchPlayer(this);
    let n = this.marker_count();
    if n <= 0 {
        return 0;
    }
    let item = |k: i8| (this.addr() + match_player::MARKERS + 4 * k as usize) as *mut usize;
    for k in 0..n {
        if *item(k) == target {
            *item(k) = *item(n - 1);
            this.set_marker_count(n - 1);
            return (n - 1) as u8;
        }
    }
    n as u8
}

/// Puts the player on the pitch at cell (8, 6) and appends him to his side's on-pitch list (`engine::ON_PITCH_PLAYERS`, 11 per side, count
/// at `engine::ON_PITCH_COUNT` + side), storing his order in +0x28; returns the new count.
pub(crate) unsafe extern "thiscall" fn take_the_field(this: usize, player: usize) -> u8 {
    let player = MatchPlayer(player);
    player.set_cell_x(8);
    player.set_cell_y(6);
    let entry = Engine(this).cell(8, 6);
    enter_cell(player, entry);
    *entry.count(side_of_player(player)) as u8
}

/// 12 × 9 float table (0xa15e44) ≤ 1.0, otherwise `exe::cm3_match_engine_is_behind_own_back_line`
/// Original: `in_danger` (0x70d630, thiscall, `al`).
pub(crate) unsafe extern "thiscall" fn in_danger(this: usize) -> u8 {
    let this = MatchPlayer(this);
    let bottom = if side_of_player(this) != 0 { 11 } else { 0 };
    let dy = (this.cell_y() as i32 - bottom).abs() as i8 as isize;
    let dx = (this.cell_x() as i32 - 4).abs() as i8 as isize;
    let v = read_f32((0xa15e44 + 4 * (dy * 9 + dx)) as usize);
    if !(v as f64 > read_f64(rdata::F64_1)) {
        return 1;
    }
    (exe::cm3_match_engine_is_behind_own_back_line(this.engine(), this) != 0) as u8
}

/// 1/2 according to the move's side and area; draw(200) decides whether to clear
/// Original: `check_move` (0x6bba80, thiscall, `al`).
pub(crate) unsafe extern "thiscall" fn check_move(this: usize) -> u8 {
    let this = Engine(this);
    let code = this.pending_play_kind();
    let p = this.pending_play_offender();
    if code == 0 || p.is_null() {
        return 1;
    }
    let side_of_move = this.possession_side();
    if p.side() == side_of_move {
        return 2;
    }
    if code != 8 {
        let area = if side_of_move == 0 { 10..=11 } else { 0..=1 };
        if (2..=6).contains(&this.pending_play_x()) && area.contains(&this.pending_play_y()) {
            return 2;
        }
    }
    if random(200) == 0 {
        return 2;
    }
    clear_move(this.addr());
    1
}

/// Returns 1 if cell (x, y) is in side `lado_b`'s useful area and no active opponent stands on it or, for outfield
/// opponents, in the neighbouring columns between the cell and the goal; else 0.
pub(crate) unsafe extern "thiscall" fn clear_path_to(this: usize, side_b: i8, x: i8, y: i8) -> u8 {
    if (side_b != 0 && y < 3) || (side_b == 0 && y > 8) {
        return 0;
    }
    for k in 0..20 {
        let p = Engine(this).player((side_b == 0) as i8, k);
        if p.position() < 0 {
            continue;
        }
        if x == p.cell_x() && y == p.cell_y() {
            return 0;
        }
        if match_player_position(p) == 1 {
            continue;
        }
        let alem = match side_b {
            1 => y > p.cell_y(),
            0 => y < p.cell_y(),
            _ => false,
        };
        let (px, cx) = (p.cell_x() as i32, x as i32);
        if alem && cx + 1 > px && cx - 1 < px {
            return 0;
        }
    }
    1
}

/// Can the match player reach cell (x, y)? 1 if he is already on it; otherwise compares the direction from the point to
/// the centre of his goal line with the direction from the point to him (must differ by less than +0x10c + 10) and
/// checks the point's distance to the goal line against the 12 x 9 distance table (0xa15e44).
pub(crate) unsafe extern "thiscall" fn reaches_the_point(this: usize, x: i8, y: i8) -> u8 {
    let this = MatchPlayer(this);
    let (jx, jy) = (this.cell_x(), this.cell_y());
    if x == jx && y == jy {
        return 1;
    }
    let bottom: i8 = if side_of_player(this) != 0 { 11 } else { 0 };
    let engine = this.engine();
    let a = exe::cm3_match_engine_get_direction_between_cells(engine, x, y, 4, bottom) as i16 as i32;
    let b = exe::cm3_match_engine_get_direction_between_cells(engine, x, y, jx, jy) as i16 as i32;
    if (a - b).abs() >= this.moment_agility() as i32 + 10 {
        return 0;
    }
    let dx = (jx as i32 - x as i32).abs() as i8 as isize;
    let dy = (jy as i32 - y as i32).abs() as i8 as isize;
    let t = read_f32((0xa15e44 + 4 * (dy * 9 + dx)) as usize);
    (exe::get_cell_distance(x, y, 4, bottom) >= t) as u8
}

/// Chooses the match's standout player: 16-bit score (disposition + 125 × (`match_player::ASSISTS` + 2 × 0x0c) + 50 ×
/// 0x03 + 35 × 0x06) and ftol(disposition × factor); stores the record's id at `adjusted_player_id`. The standout among
/// the first (`squad_rules()` of the fixture & 0xf) + 11 of each side (inactive ones, with 0x20 = 0xff, left out):
/// score (16 bits) = disposition `match_rating()` + 125 × (`match_player::ASSISTS` + 2 × 0x0c) + 50 × 0x03 + 35 × 0x06;
/// replaces only with a higher score and ftol(disposition × factor) not lower. Stores the first dword of the player
/// sheet (`match_player::STAFF`) at `adjusted_player_id`.
/// Original: `choose_standout` (0x6d0f80, among the (match byte 0x4d & 0xf) + 11 of each side, thiscall).
pub(crate) unsafe extern "thiscall" fn choose_standout(this: usize) {
    let this = Engine(this);
    let fixture = Fixture(this.r#match());
    let n = ((fixture.squad_rules() as i8) & 0xf) + 0xb;
    let (mut melhor, mut pontos, mut value) = (0usize, 0i16, 0i16);
    for l in 0..2usize {
        for k in 0..n.max(0) as usize {
            let p = this.player(l as i8, k);
            if p.position() < 0 && p.minute_off() == -1 {
                continue;
            }
            let disp = p.match_rating();
            let v = ftol(disp as f64 * read_f64(rdata::F64_0_001)) as i16;
            let u = |o: usize| read_i8(p.addr() + o) as u8 as i16;
            let pt = disp
                .wrapping_add(125i16.wrapping_mul(u(match_player::ASSISTS).wrapping_add(2 * u(0x0c))))
                .wrapping_add(50i16.wrapping_mul(u(0x03)))
                .wrapping_add(35i16.wrapping_mul(u(0x06)));
            if melhor == 0 || (pt > pontos && v >= value) {
                melhor = p.addr();
                pontos = pt;
                value = v;
            }
        }
    }
    if melhor != 0 {
        this.set_adjusted_player_id(**((melhor + match_player::STAFF) as *const *const u32));
    }
}

/// Picks a player of a side (index 0..19, 0xff if none) by a role-weighted draw: highest random(25) x factor, the
/// factor set by the role bits of his tactical position (1.2/1.2/0.65/0.5/0.35; role 0x40: 0.25 or 0.15) and scaled by
/// work rate (+0x44), positioning (+0x39) and tackling (+0x3e). As in the original, the factor reuses the argument slot
/// and carries over to players without a role bit.
pub(crate) unsafe extern "thiscall" fn choose_by_role_b(this: usize, argument: u32) -> u8 {
    let side_b = argument as i8;
    let mut factor = f32::from_bits(argument);
    let mut best = 0.0f32;
    let mut chosen: u8 = 0xff;
    for k in 0..20u8 {
        let p = Engine(this).player(side_b, k as usize);
        if p.position() < 0 {
            continue;
        }
        let role = match_player_position(p);
        if role & 1 != 0 {
            continue;
        }
        let bits = if role & 6 != 0 {
            Some(0x3f99999a)
        } else if role & 8 != 0 {
            Some(0x3f266666)
        } else if role & 0x10 != 0 {
            Some(0x3f000000)
        } else if role & 0x20 != 0 {
            Some(0x3eb33333)
        } else if role & 0x40 != 0 {
            Some(if role & 0x700 != 0 { 0x3e800000 } else { 0x3e19999a })
        } else {
            None
        };
        if let Some(b) = bits {
            factor = f32::from_bits(b);
        }
        let person = p.player();
        if !person.is_null() {
            let a = person.work_rate();
            if a > 15 {
                factor *= read_f32(rdata::F32_1_100000024);
            } else if a > 10 {
                factor *= read_f32(rdata::F32_1_049999952);
            } else if a < 5 {
                factor *= read_f32(rdata::F32_0_9499999881);
            }
            for o in [0x39, 0x3e] {
                let a = read_i8(person.addr() + o);
                if a > 15 {
                    factor *= read_f32(rdata::F32_1_100000024);
                } else if a < 5 {
                    factor *= read_f32(rdata::F32_0_9499999881);
                }
            }
        }
        let v = random(0x19) as f64 * factor as f64;
        if chosen == 0xff || v > best as f64 {
            best = v as f32;
            chosen = k;
        }
    }
    chosen
}

/// Writes into `x`/`y` the formation cell of `jogador` (`this` = match engine), read from his side's formation table
/// (`engine::FORMATION_TABLE`, 216 bytes per position; low and high nibble of one byte), using a different field depending on whether his
/// side has the ball (`engine::POSSESSION_SIDE`), the other side has it, or nobody does.
pub(crate) unsafe extern "thiscall" fn formation_square(this: usize, player: usize, x: *mut u8, y: *mut u8) {
    let this = Engine(this);
    let player = MatchPlayer(player);
    let l = this.possession_side();
    let jl = player.side();
    let field = match l {
        0 if jl == 0 => 0x9f,
        0 => 0x30,
        1 if jl == 1 => 0xa4,
        1 => 0x3b,
        _ => 0x35,
    };
    let read = || {
        let table = *((this.addr() as isize + (engine::FORMATION_TABLE as isize) + 4 * player.side() as isize) as *const isize);
        *((table + 216 * player.position() as isize + field) as *const u8)
    };
    *x = read() & 0xf;
    *y = read() >> 4;
}

/// Writes ftol(a / total x 100) and its complement to 100 into the engine bytes pa and pb; 50/50 when total is not
/// positive.
pub(crate) unsafe fn write_percent_pair(this: usize, a: i32, total: i32, pa: isize, pb: isize) {
    let (x, y) = if total > 0 {
        let v = ftol(a as f64 / total as f64 * read_f32(rdata::F32_100) as f64) as u8;
        (v, 100u8.wrapping_sub(v))
    } else {
        (50, 50)
    };
    *((this as isize + pa) as *mut u8) = x;
    *((this as isize + pb) as *mut u8) = y;
}

/// Computes the match percentages (possession and similar stats) for index `i` and the totals 3 and 4, from the
/// counters in the engine's six tables at +0x8f02..+0x8f66, writing each complementary pair of percentages.
pub(crate) unsafe extern "thiscall" fn compute_percentages(this: usize, i: i8) {
    for s in [i as isize, 3, 4] {
        let c = |o: isize| *((this as isize + o + 4 * s) as *const i32);
        write_percent_pair(this, c(0x8f52), c(0x8f52).wrapping_add(c(0x8f16)), 0xf5dd + s, 0xf609 + s);
        write_percent_pair(this, c(0x8f2a), c(0x8f2a).wrapping_add(c(0x8f3e)), 0xf5d8 + s, 0xf60e + s);
        write_percent_pair(this, c(0x8f66), c(0x8f66).wrapping_add(c(0x8f02)), 0xf613 + s, 0xf5d3 + s);
        let a = c(0x8f02).wrapping_add(c(0x8f2a)).wrapping_add(c(0x8f52));
        let total = a.wrapping_add(c(0x8f66)).wrapping_add(c(0x8f3e)).wrapping_add(c(0x8f16));
        write_percent_pair(this, a, total, 0xf5ce + s, 0xf604 + s);
    }
}

/// Third weighted choice of a side's player by role (`argumento` = side byte / float factor, `modo`): for each active
/// outfield player, a role weight (0.4 to 1.1) adjusted by his player data and a roll, times a random score from his
/// float match attributes (+0xc9 with `modo`, else various weighted sums); returns the slot (0..19) of the highest
/// score, 0xff with none, and leaves the factor in the argument.
pub(crate) unsafe extern "thiscall" fn choose_by_role_c(this: usize, argument: u32, mode: u32) -> u8 {
    let side_b = argument as i8;
    let mut factor = f32::from_bits(argument);
    let mut best = 0.0f32;
    let mut chosen: u8 = 0xff;
    for k in 0..20u8 {
        let p = Engine(this).player(side_b, k as usize);
        if p.position() < 0 {
            continue;
        }
        let role = match_player_position(p);
        if role & 1 != 0 {
            continue;
        }
        let bits = if role & 2 != 0 {
            Some(0x3ecccccd)
        } else if role & 4 != 0 {
            Some(0x3ee66666)
        } else if role & 8 != 0 {
            Some(0x3f000000)
        } else if role & 0x10 != 0 {
            Some(0x3f400000)
        } else if role & 0x20 != 0 {
            Some(0x3f59999a)
        } else if role & 0x40 != 0 {
            Some(if role & 0x700 != 0 { 0x3f8ccccd } else { 0x3f800000 })
        } else {
            None
        };
        if let Some(b) = bits {
            factor = f32::from_bits(b);
        }
        let person = p.player();
        if !person.is_null() {
            let w = person.current_ability();
            factor = if w > 0x8c {
                factor * read_f32(rdata::F32_1_399999976)
            } else if w < 0x3c {
                factor * read_f32(rdata::F32_0_6000000238)
            } else {
                (w as f64 * read_f64(rdata::F64_0_01) * factor as f64) as f32
            };
            let r = random(person.consistency() as i32);
            if r < random(0x14) {
                factor *= read_f32(rdata::F32_0_6999999881);
            }
        }
        let f = |o: usize| read_f32(p.addr() + o) as f64;
        let mut v = if mode as u8 != 0 {
            random(ftol(f(match_player::PENALTIES))) as f64
        } else if random(7) == 0 {
            random(ftol(f(match_player::FREE_KICKS) + read_f32(rdata::F32_15) as f64)) as f64
        } else if random(3) != 0 {
            let x = f(match_player::FLAIR) * read_f64(rdata::F64_0_1) + f(match_player::DRIBBLING) * read_f64(rdata::F64_0_45) + f(match_player::LONG_SHOTS) * read_f64(rdata::F64_0_35) + f(match_player::ANTICIPATION) * read_f64(rdata::F64_0_35) + f(match_player::FINISHING) + read_f64(rdata::F64_18);
            random(ftol(x)) as f64 * factor as f64
        } else {
            let x = f(match_player::STRENGTH) * read_f64(rdata::F64_0_25) + f(match_player::JUMPING) * read_f64(rdata::F64_0_75) + f(match_player::HEADING) + read_f32(rdata::F32_10) as f64;
            random(ftol(x)) as f64 * factor as f64
        };
        if v > read_f32(rdata::F32_25) as f64 {
            let v32 = v as f32;
            v = v32 as f64 - random(5) as f64;
        }
        if chosen == 0xff || v > best as f64 {
            best = v as f32;
            chosen = k;
        }
    }
    chosen
}

/// Multiplies the match player's condition (+0x1a2, float) by `fator`, with a floor of 2 x (25 - the person byte +0x5d)
/// and set to 100 when the product exceeds a ceiling.
pub(crate) unsafe extern "thiscall" fn apply_factor(this: usize, factor: f32) {
    let this = MatchPlayer(this);
    let c = (this.addr() + match_player::CONFIDENCE) as *mut f32;
    let produto = factor as f64 * *c as f64;
    *c = produto as f32;
    let minimum = ((25 - this.staff().temperament() as i32) * 2) as f32;
    let v = if produto > minimum as f64 { produto } else { minimum as f64 };
    *c = v as f32;
    if v > read_f64(rdata::F64_100) {
        *c = 100.0;
    }
}

/// Calls MATCH_PLAYER scale_anger (`exe::match_player_scale_anger`, FN_MATCH_PLAYER_SCALE_ANGER) for player p with a factor.
pub(crate) unsafe fn match_player_scale_anger(p: MatchPlayer, factor: f32) {
    exe::match_player_scale_anger(p, factor)
}

/// Match player: a value from his physical condition (+0x1a2) and byte +0xff; when `alvo` is the player stored at
/// +0x1a6 [inference: the last one who fouled him] it uses its own formula with (byte +0xff + 5). Returns the truncated
/// value.
pub(crate) unsafe extern "thiscall" fn value_by_condition(this: usize, target: usize) -> i32 {
    let this = MatchPlayer(this);
    let base = this.confidence() as f64 * read_f64(rdata::F64_0_01) + read_f64(rdata::F64_0_75);
    let b = this.anger() as i32;
    if target != 0 && target == this.last_fouled_by() {
        ftol(base * (b + 5) as f64 * read_f64(rdata::F64_2_5))
    } else {
        ftol((base * b as f64 + read_f64(rdata::F64_5)) * read_f64(rdata::F64_0_5))
    }
}

/// Match engine: applies factor `fator` to player `jogador` and a derived factor to his team-mates who have a player
/// record (on the pitch: (f + c) x c'; off it: f x c + c') through the match player's anger scaling [inference].
pub(crate) unsafe extern "thiscall" fn apply_to_team(this: usize, player: usize, factor: f32) {
    for k in 0..20 {
        let p = Engine(this).player(side_of_player(MatchPlayer(player)), k);
        if p.staff().is_null() {
            continue;
        }
        let f = if p.addr() == player {
            factor
        } else if p.position() >= 0 {
            ((factor as f64 + read_f64(rdata::F64_1)) * read_f64(rdata::F64_0_5)) as f32
        } else {
            (factor as f64 * read_f64(rdata::F64_0_1666666667) + read_f64(rdata::F64_0_83)) as f32
        };
        match_player_scale_anger(p, f);
    }
}

/// Applies the factor to every player of side `lado_b` who has a person record (+0x69), scaling each one's
/// anger/aggression via match_player_scale_anger.
pub(crate) unsafe extern "thiscall" fn apply_to_side(this: usize, side_b: i8, factor: f32) {
    for k in 0..20 {
        let p = Engine(this).player(side_b, k);
        if !p.staff().is_null() {
            match_player_scale_anger(p, factor);
        }
    }
}

/// Picks a player of side `lado_b`: each active player draws a random number up to his foul-chance value + 5 (+25 in
/// mode 2), weighted 0.2 for the goalkeeper and 1.0 otherwise; the highest wins. Returns the player's slot (0..19) or
/// 0xff.
pub(crate) unsafe extern "thiscall" fn choose_by_condition(this: usize, side_b: i8, mode: u32) -> u8 {
    let mut best = 0.0f32;
    let mut chosen: u8 = 0xff;
    for k in 0..20u8 {
        let p = Engine(this).player(side_b, k as usize);
        if p.position() < 0 {
            continue;
        }
        let factor = if match_player_position(p) & 1 != 0 { f32::from_bits(0x3e4ccccd) } else { 1.0 };
        let v = exe::match_player_get_foul_chance(p, 0) as i8 as i32 + if mode as u8 == 2 { 0x19 } else { 5 };
        let v = random(v) as f64 * factor as f64;
        if chosen == 0xff || v > best as f64 {
            best = v as f32;
            chosen = k;
        }
    }
    chosen
}

/// Forwards to the match referee's decide_foul (referee object at engine + 0xf5b2) for player `j` and code `codigo`,
/// writing the foul type and value; returns its result.
pub(crate) unsafe extern "thiscall" fn engine_decide_foul(this: usize, j: usize, code: u16, kind: *mut u8, value: *mut u8) -> u8 {
    let this = Engine(this);
    exe::match_official_check_foul(this.addr() + engine::REFEREE, j, code, kind, value)
}

/// Match engine: asks the engine's referee (`engine::REFEREE`) to decide the punishment for a foul by `j` on `outro` (card type,
/// severity, weight and sending-off flag), via MatchOfficial::punish_move.
pub(crate) unsafe extern "thiscall" fn engine_punish_move(this: usize, j: usize, other: usize, kind: *mut u8, x: i8, sev: i8, flag: u8, weight: *mut f32, send_off: u8) {
    let this = Engine(this);
    exe::match_official_decide_foul_punishment(this.addr() + engine::REFEREE, j, other, kind, x, sev, flag, weight, send_off)
}

/// Forwards the foul punishment to the match engine's referee (this + 0xf5b2), i.e. calls punish_foul there.
pub(crate) unsafe extern "thiscall" fn engine_punish_foul(this: usize, j: usize, kind: *mut u8, x: i8, sev: i8, flag: u8, weight: *mut f32) {
    let this = Engine(this);
    exe::match_official_decide_booking(this.addr() + engine::REFEREE, j, kind, x, sev, flag, weight)
}

/// Chooses which player of the side takes the shot: each active outfield player gets a weight by role (from 0.15 for
/// defenders to 1.05 for forwards), adjusted by his rating (+5) and attributes, and a random draw based on his
/// attributes; with `modo` a different draw is used. The best draw wins, but 1 time in 5 the choice is discarded
/// (0xff). Returns the slot or 0xff.
pub(crate) unsafe extern "thiscall" fn choose_by_role_e(this: usize, argument: u32, mode: u32) -> u8 {
    let side_b = argument as i8;
    let mut factor = f32::from_bits(argument);
    let mut best = 0.0f32;
    let mut chosen: u8 = 0xff;
    for k in 0..20u8 {
        let p = Engine(this).player(side_b, k as usize);
        if p.position() < 0 {
            continue;
        }
        let role = match_player_position(p);
        if role & 1 != 0 {
            continue;
        }
        let strong = role & 0x880 != 0;
        let bits = if role & 2 != 0 {
            Some(0x3e19999a)
        } else if role & 4 != 0 {
            Some(0x3e4ccccd)
        } else if role & 8 != 0 {
            Some(if strong { 0x3f000000 } else { 0x3e99999a })
        } else if role & 0x10 != 0 {
            Some(if strong { 0x3f266666 } else { 0x3f4ccccd })
        } else if role & 0x20 != 0 {
            Some(0x3f866666)
        } else if role & 0x40 != 0 {
            Some(if role & 0x700 != 0 { 0x3f733333 } else { 0x3f59999a })
        } else {
            None
        };
        if let Some(b) = bits {
            factor = f32::from_bits(b);
        }
        let person = p.player();
        if !person.is_null() {
            let w = person.current_ability();
            factor = if w > 0x8c {
                factor * read_f32(rdata::F32_1_399999976)
            } else if w < 0x3c {
                factor * read_f32(rdata::F32_0_6000000238)
            } else {
                (w as f64 * read_f64(rdata::F64_0_01) * factor as f64) as f32
            };
            for o in [0x37, 0x43] {
                let a = read_i8(person.addr() + o);
                if a > 15 {
                    factor *= read_f32(rdata::F32_1_100000024);
                } else if a < 6 {
                    factor *= read_f32(rdata::F32_0_8000000119);
                } else if a < 10 {
                    factor *= read_f32(rdata::F32_0_9499999881);
                }
            }
            if mode as u8 == 0 {
                let t = [0x40, 0x36, 0x26, 0x1b].iter().fold(0u8, |t, &o| t.wrapping_add(read_i8(person.addr() + o) as u8)) as i8;
                if t > 0x4b {
                    factor *= read_f32(rdata::F32_1_25);
                } else if t > 0x3c {
                    factor *= read_f32(rdata::F32_1_049999952);
                } else if t < 0x19 {
                    factor = (factor as f64 * read_f64(rdata::F64_0_75)) as f32;
                } else if t < 0x28 {
                    factor *= read_f32(rdata::F32_0_9499999881);
                }
            }
            let r = random(person.consistency() as i32);
            if r < random(0x14) {
                factor *= read_f32(rdata::F32_0_75);
            }
        }
        let f = |o: usize| read_f32(p.addr() + o) as f64;
        let v = if mode as u8 != 0 {
            random(ftol(f(match_player::FREE_KICKS) - f(match_player::FINISHING) - f(match_player::JUMPING) + read_f32(rdata::F32_50) as f64)) as f64
        } else if random(5) != 0 {
            random(ftol(f(match_player::VISION) + f(match_player::PASSING) + f(match_player::CROSSING) + read_f32(rdata::F32_5) as f64)) as f64 * factor as f64
        } else {
            random(ftol(f(match_player::HEADING) + read_f32(rdata::F32_5) as f64)) as f64 * factor as f64
        };
        if chosen == 0xff || v > best as f64 {
            best = v as f32;
            chosen = k;
        }
    }
    if random(5) != 0 { chosen } else { 0xff }
}

/// Por zona da bola (y <= 3, < 8, o resto): contadores do lado 0 e do lado 1 (por periodo, total,
/// total da janela, janela de bytes) e as palavras da zona (por periodo, total, total da janela).
pub(crate) const POSSESSION_ZONES: [([usize; 4], [usize; 4], [usize; 3]); 3] = [
    ([0x8f52, 0x8f5e, 0x8f62, 0x8e2d], [0x8f16, 0x8f22, 0x8f26, 0x8d88], [0x1f6, 0x1fc, 0x1fe]),
    ([0x8f2a, 0x8f36, 0x8f3a, 0x8dbf], [0x8f3e, 0x8f4a, 0x8f4e, 0x8df6], [0x200, 0x206, 0x208]),
    ([0x8f02, 0x8f0e, 0x8f12, 0x8d51], [0x8f66, 0x8f72, 0x8f76, 0x8e64], [0x20a, 0x210, 0x212]),
];

/// Counts one possession tick for side `lado_b` in the ball's zone (by ball row: defence, midfield, attack), per period
/// (first half, second half, extra time, from engine `engine::PERIOD_END`). With `janela`, also keeps rolling totals over the last
/// 55 ticks (circular index `engine::POSSESSION_WINDOW_INDEX`), removing the outgoing tick; without it, side -1 is not counted.
pub(crate) unsafe extern "thiscall" fn possession_statistic(this: usize, side_b: i8, window: u8) {
    let this = Engine(this);
    let w16 = |o: isize| (this.addr() as isize + o) as *mut u16;
    let w32 = |o: isize| (this.addr() as isize + o) as *mut i32;
    let b8 = |o: isize| (this.addr() as isize + o) as *mut i8;
    let mais16 = |o: isize| *w16(o) = (*w16(o)).wrapping_add(1);
    let mais32 = |o: isize| *w32(o) = (*w32(o)).wrapping_add(1);
    let per = match *w16(0x8ed4) {
        0x1ef => 0,
        0x3de => 1,
        _ => 2,
    };
    mais16(0x214 + 2 * per);
    mais16(0x21a);
    let y = this.ball_y();
    let z = if y <= 3 { 0 } else if y < 8 { 1 } else { 2 };
    let (l0, l1, pal) = POSSESSION_ZONES[z];
    let contadores = match side_b {
        0 => Some(l0),
        1 => Some(l1),
        _ => None,
    };
    if window == 0 {
        if side_b == -1 {
            return;
        }
        if let Some(c) = contadores {
            mais32(c[0] as isize + 4 * per);
            mais32(c[1] as isize);
        }
        mais16(pal[0] as isize + 2 * per);
        mais16(pal[1] as isize);
        return;
    }
    let i = this.possession_window_index() as isize;
    for (o, b) in [(0x1fe, 0xa), (0x208, 0x41), (0x212, 0x78)] {
        *w16(o) = (*w16(o)).wrapping_sub(*b8(b + i) as i16 as u16);
    }
    let jan = [(0x8f12, 0x8d51), (0x8f26, 0x8d88), (0x8f3a, 0x8dbf), (0x8f4e, 0x8df6), (0x8f62, 0x8e2d), (0x8f76, 0x8e64)];
    for (o, b) in jan {
        *w32(o) = (*w32(o)).wrapping_sub(*b8(b + i) as i32);
    }
    for (_, b) in jan {
        *b8(b + i) = 0;
    }
    if let Some(c) = contadores {
        mais32(c[0] as isize + 4 * per);
        mais32(c[1] as isize);
        mais32(c[2] as isize);
        *b8(c[3] as isize + i) = 1;
    }
    mais16(pal[0] as isize + 2 * per);
    mais16(pal[1] as isize);
    mais16(pal[2] as isize);
    for (k, b) in [0xa, 0x41, 0x78].into_iter().enumerate() {
        *b8(b + i) = (k == z) as i8;
    }
    let n = (i as u8).wrapping_add(1) as i8;
    *b8(0x8e9b) = if n >= 0x37 { 0 } else { n };
}

/// Builds each side's summary at engine + 0xf5c0 + 0x36 x side: each player's 1..10 match rating (+0x1b from
/// disposition +0x35) and sums of several attribute bytes and words.
pub(crate) unsafe fn summarize_sides(engine: Engine) {
    for lado_b in 0..2usize {
        let c = engine.addr() + engine::SIDE_SUMMARY + 0x36 * lado_b;
        let b8 = |o: isize| (c as isize + o) as *mut u8;
        for o in [2, 0, 1, -2, -1] {
            *b8(o) = 0;
        }
        for o in (0x22..=0x30).step_by(2) {
            write_u16(c + o, 0);
        }
        *b8(0xb) = 0;
        *b8(0xc) = 0;
        for k in 0..20 {
            let p = engine.player(lado_b as i8, k);
            let rating = (p.addr() + match_player::MATCH_GRADE) as *mut i8;
            *rating = ((p.match_rating() as i32 + 500) / 1000) as i8;
            if *rating > 10 {
                *rating = 10;
            }
            if *rating < 1 {
                *rating = 1;
            }
            let u = |o: usize| read_u8(p.addr() + o);
            for (dst, src) in [(2isize, 0xf), (0, 0xd), (1, 0xe), (-2, 0xa), (-1, 0xb)] {
                *b8(dst) = (*b8(dst)).wrapping_add(u(src));
            }
            for (dst, src) in [(0x22, 1), (0x24, 2), (0x26, 4), (0x28, 5), (0x2a, 7), (0x2c, 8), (0x2e, 9), (0x30, 0x12)] {
                write_u16(c + dst, read_u16(c + dst).wrapping_add(u(src) as u16));
            }
            *b8(0xb) = (*b8(0xb)).wrapping_add(u(match_player::RED_CARDS));
            *b8(0xc) = (*b8(0xc)).wrapping_add(u(match_player::YELLOW_CARDS));
        }
    }
}

/// Match summary at time `momento` (`this` = match engine): at 0 or 1 rolls the tempo values (`engine::TEMPO_ROLL_A`, `engine::TEMPO_ROLL_B` in
/// 3..=9; `engine::TEMPO_GOALS_ROLL` from a roll plus the goals, at least 10) and summarizes both sides; at 0x3de (full time) only
/// summarizes; always recomputes the possession percentages for the current period (`engine::PERIOD_END`).
pub(crate) unsafe extern "thiscall" fn match_summary(this: usize, moment: i16) {
    let this = Engine(this);
    let per = match this.period_end() as u16  {
        0x1ef => 0i8,
        0x3de => 1,
        _ => 2,
    };
    match moment {
        0 | 1 => {
            write_f32(this.addr() + engine::TEMPO_ROLL_A, ((random(7) as u8).wrapping_add(3) as i8) as f32);
            write_f32(this.addr() + engine::TEMPO_ROLL_B, ((random(7) as u8).wrapping_add(3) as i8) as f32);
            let estados = |r: i32| r + (this.score() as u8) as i32 + (this.score_side1() as u8) as i32;
            let t = estados(random(5));
            let t = if t < 10 { 10 } else { estados(random(5)) };
            write_f32(this.addr() + engine::TEMPO_GOALS_ROLL, (t as u8 as i8) as f32);
            summarize_sides(this);
        }
        0x3de => summarize_sides(this),
        _ => {}
    }
    exe::cm3_match_engine_compute_possession_percentages(this, per);
}

/// Returns the active player of side `lado_b` closest to cell (a, b) (excluding goalkeepers, and without `todos` those
/// with +0x2b > 1); zero distance returns immediately; 0 if none.
pub(crate) unsafe extern "thiscall" fn closest_on_side(this: usize, side_b: i8, a: i8, b: i8, all: u8) -> usize {
    let mut best = 5000.0f32;
    let mut chosen = 0;
    for k in 0..20 {
        let p = Engine(this).player(side_b, k);
        if p.position() < 0 || match_player_position(p) == 1 || (all == 0 && p.busy() > 1) {
            continue;
        }
        let d = match_player_distance_to_cell(p.addr(), a, b);
        if d == 0.0 || d.is_nan() {
            return p.addr();
        }
        if d < best {
            best = d;
            chosen = p.addr();
        }
    }
    chosen
}

/// Scores grid cell (x, y) for player j in choose_square (turn arc, tactics table, blockers, side bias...); None when
/// the cell is not eligible.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn score_cell_for_player(engine: Engine, j: MatchPlayer, x: i8, y: i8, v: f32, d: i8, flags: u8, target: (i8, i8)) -> Option<f64> {
    let (jx, jy) = (j.cell_x(), j.cell_y());
    let flag2 = flags & 2 != 0;
    if x < 0 || x >= 9 || (jx == x && jy == y && flag2) {
        return None;
    }
    if flag2 {
        if exe::match_player_is_cell_within_turn_arc(j, x, y) == 0 {
            return None;
        }
    }
    let t = table_by_position(engine.addr(), j, 0x8ebc);
    if t as u8 & 0x30 != 0 && t & 0x880 != 0 && (2..=6).contains(&x) && !(2..=6).contains(&jx) && flags & 1 == 0 {
        return None;
    }
    let home = engine.cell(x, y).addr() as isize;
    let opp = (side_of_player(j) == 0) as isize;
    let mut bl: i8 = 0;
    let mut base = v;
    if flag2 {
        bl = *((home + (grid_cell::OCCUPANT_COUNT as isize) + opp) as *const i8);
        if bl != 0 {
            let person = j.player();
            let r = random(person.dribbling() as i32);
            if r > random(3) {
                bl = (bl as i32 - 2).max(0) as i8;
            }
        }
        base = (v as f64 - (bl as f64 - read_f64(rdata::F64_0_5))) as f32;
        let l = side_of_player(j);
        let ajusta = match j.preferred_foot() {
            1 => if l == 0 { x < jx || (x == jx && x < 4) } else { x > jx || (x == jx && x > 4) },
            0 => if l == 0 { x > jx || (x == jx && x > 4) } else { x < jx || (x == jx && x < 4) },
            _ => false,
        };
        if ajusta {
            base = (base as f64 - j.weak_foot_deficit() as f64 * read_f64(rdata::F64_0_125)) as f32;
        }
    } else {
        let cell = engine.cell(x, y);
        for i in 0..*cell.count(opp as i8) {
            if cell.occupant(opp as i8, i).is_some_and(|p| p.position() >= 0 && p.busy() < 2) {
                bl = bl.wrapping_add(1);
            }
        }
    }
    let mut s = if bl != 0 && !flag2 {
        base as f64 - 2.0 * (bl as f64 * bl as f64)
    } else {
        let mut best = 5000.0f32;
        let mut zero = false;
        for k in 0..20 {
            let p = engine.player(opp as i8, k).addr();
            if read_i8(p + match_player::POSITION) < 0 || match_player_position(MatchPlayer(p)) & 1 != 0 {
                continue;
            }
            let dist = match_player_distance_to_cell(p, x, y);
            if dist == 0.0 || dist.is_nan() {
                zero = true;
                break;
            }
            if dist < best {
                best = dist;
            }
        }
        let m = if zero { read_f32(rdata::F32_0) } else { best } as f64;
        m * m + base as f64
    };
    let (l, yj) = (side_of_player(j), j.cell_y());
    let mut early_return = false;
    if (l == 0 && y < yj) || (l == 1 && y > yj) {
        if flags & 8 == 0 {
            s -= read_f64(rdata::F64_4_5);
            early_return = true;
        }
    } else {
        s += if y == jy { read_f64(rdata::F64_0_5) } else { read_f64(rdata::F64_4) };
    }
    if d > 0 {
        s -= (d as i32 * 4) as f64;
    }
    if early_return {
        return Some(s);
    }
    if (!flag2 || flags & 1 != 0) && !(3..=8).contains(&y) && x < 6 && x > 2 {
        s += read_f64(rdata::F64_3_5);
    }
    if x == 4 || (x > 2 && jx < 4 && jx >= x) || (x < 6 && jx > 4 && jx <= x) {
        s += read_f64(rdata::F64_3);
    }
    let (a, b) = (jx as i32 - 4, x as i32 - 4);
    if !flag2 {
        if jx > 4 && a < b {
            s -= (3 * a) as f64;
        } else if jx < 4 && a > b {
            s -= (3 * (4 - jx as i32)) as f64;
        }
    } else {
        if !(2..=6).contains(&jx) && !(2..=6).contains(&x) && flags & 1 == 0 {
            s += j.teamwork() as f64 * read_f64(rdata::F64_0_25);
        }
        if jx >= 4 && a < b {
            s -= a as f64 * read_f64(rdata::F64_2_5);
        } else if jx <= 4 && a > b {
            s -= (4 - jx as i32) as f64 * read_f64(rdata::F64_2_5);
        }
        if target == (x, y) {
            s += read_f32(rdata::F32_2_5) as f64;
        }
    }
    Some(s)
}

/// Match engine: chooses for player `j` the neighbouring cell (3 x 3 around his position +0x102/+0x103) with the best
/// score above 7.5, weighing opponents in or near the cell, retreat, the offside line (flag 4), the central band and
/// the previous target (`*sx`, `*sy` with flag 2). Writes the cell (or -1) to `*sx`/`*sy` and returns whether one was
/// found; without flag 2 a player lacking +0x107 and +0x105 does not move (returns 0).
pub(crate) unsafe extern "thiscall" fn choose_square(this: usize, j: usize, sx: *mut i8, sy: *mut i8, flags: u32) -> u8 {
    let j = MatchPlayer(j);
    let engine = Engine(this);
    let fl = flags as u8;
    let (jx, jy) = (j.cell_x(), j.cell_y());
    let mut v = 0.0f32;
    if fl & 2 == 0 && j.moment_movement() == 0 {
        if j.moment_anticipation() == 0 {
            return 0;
        }
        let r = random(6);
        v = (r - random(6)) as f32;
    }
    let target = (*sx, *sy);
    let (mut bx, mut by) = (-1i8, -1i8);
    let mut best = 7.5f32;
    let (y0, y1) = (jy.wrapping_sub(1), jy.wrapping_add(1));
    let mut y = y0;
    while y0 <= y1 {
        'row: {
            if !(0..12).contains(&y) {
                break 'row;
            }
            let mut d: i8 = -10;
            if fl & 4 != 0 {
                let l = side_of_player(j);
                d = if j.moment_movement() < 2 {
                    let base = if l == 1 { engine.offside_line_side1().wrapping_sub(y) } else { y.wrapping_sub(engine.offside_line() as i8) };
                    let r1 = random(3) as i8;
                    let r2 = random(3) as i8;
                    base.wrapping_sub(r1).wrapping_add(r2)
                } else if l == 1 {
                    engine.offside_line_side1().wrapping_sub(y)
                } else {
                    y.wrapping_sub(engine.offside_line() as i8)
                };
                if j.moment_decisions() != 0 {
                    let i = (side_of_player(j) == 0) as usize;
                    if read_u32(engine.addr() + formation_fields::SIZE * i + engine::TACTICS_FLAGS) & tactics_flags::OFFSIDE_TRAP != 0 {
                        d = d.wrapping_add(1);
                    }
                }
                if d > 2 {
                    break 'row;
                }
            }
            let (x0, x1) = (jx.wrapping_sub(1), jx.wrapping_add(1));
            let mut x = x0;
            while x0 <= x1 {
                if let Some(s) = score_cell_for_player(engine, j, x, y, v, d, fl, target) {
                    if !(s < best as f64) && !s.is_nan() {
                        bx = x;
                        by = y;
                        best = s as f32;
                    }
                }
                x = x.wrapping_add(1);
                if x > x1 {
                    break;
                }
            }
        }
        y = y.wrapping_add(1);
        if y > y1 {
            break;
        }
    }
    *sy = by;
    *sx = bx;
    (bx > -1) as u8
}

/// TapeCall a `search_on_side` (`exe::cm3_match_engine_try_cell_interception`) feita pelo tracado: (lado, casa, distancia, a4, tipo, a6).
pub(crate) type SearchOnSideCall<'a> = &'a mut dyn FnMut(i8, usize, u32, u32, u32, u32) -> u8;

/// `0x6ccb60` with the call to `0x6cd330` injected: walks the cells of the line from (x0, y0) to (x1, y1) looking for a
/// player.
///
/// Uses the major axis with accumulated error, Bresenham-style; the final cell is only included if the line is a single
/// point. In each cell it asks `search_on_side` for a player of a randomly drawn side and then of the other, with the
/// distance from the origin (12 × 9 table; outside it, 1000). The first hit returns 1; leaving the pitch or reaching
/// the end returns 0. The type (by `codigo`) is passed along.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn trace_line_interception_with(engine: usize, x0: i8, y0: i8, x1: i8, y1: i8, code: i8, a6: u32, a7: u32, call: SearchOnSideCall) -> u8 {
    let kind: u8 = match code {
        9 | 62 | 90 => {
            let r = random(*(&a6 as *const u32 as *const i16) as i32 + 0xbb8);
            (r != 0) as u8 + 4
        }
        31 | 54 | 60 | 61 => random(4) as u8 + 1,
        6 | 8 | 30 | 52 | 55 | 91 | 92 | 94 => 4,
        _ => 0,
    };
    let ddx = (x1 as i32 - x0 as i32).abs() as i8;
    let ddy = (y1 as i32 - y0 as i32).abs() as i8;
    let sign = |v: i32| if v >= 0 { 1i8 } else { -1 };
    // (is the x axis the major one?, major-axis step, minor step, major delta, minor delta)
    let (eixo_x, step_towards, passo_menor) = if ddx >= ddy {
        if x0 < x1 { (true, 1i8, sign(y1 as i32 - y0 as i32)) } else { (true, -1, sign(y1 as i32 - y0 as i32)) }
    } else if y0 < y1 {
        (false, 1, sign(x1 as i32 - x0 as i32))
    } else {
        (false, -1, sign(x1 as i32 - x0 as i32))
    };
    let (dmaior, dmenor) = if eixo_x { (ddx, ddy) } else { (ddy, ddx) };
    let (mut x, mut y) = (x0, y0);
    let mut error: i8 = 0;
    let away = |x: i8, y: i8| !(0..=8).contains(&x) || !(0..=11).contains(&y);
    loop {
        if away(x, y) {
            return 0;
        }
        if error >= dmaior {
            error = error.wrapping_sub(dmaior);
            if eixo_x { y = y.wrapping_add(passo_menor) } else { x = x.wrapping_add(passo_menor) }
        }
        let target = x == x1 && y == y1 && (ddx != 0 || ddy != 0);
        if !target {
            if away(x, y) {
                return 0;
            }
            let home = Engine(engine).cell(x, y).addr();
            let r = random(2) as i8;
            let ex = (x as i32 - x0 as i32).abs() as i8;
            let ey = (y as i32 - y0 as i32).abs() as i8;
            let dist = if (0..=8).contains(&ex) && (0..=11).contains(&ey) { *((G_CELL_DISTANCE_TABLE + 4 * (ey as usize * 9 + ex as usize)) as *const u32) } else { 0x447a0000 };
            if call(r, home, dist, a6, kind as u32, a7) != 0 || call((r == 0) as i8, home, dist, a6, kind as u32, a7) != 0 {
                return 1;
            }
        }
        error = error.wrapping_add(dmenor);
        if eixo_x {
            x = x.wrapping_add(step_towards);
            if (step_towards > 0 && x > x1) || (step_towards < 0 && x < x1) {
                return 0;
            }
        } else {
            y = y.wrapping_add(step_towards);
            if (step_towards > 0 && y > y1) || (step_towards < 0 && y < y1) {
                return 0;
            }
        }
    }
}

/// Traces a move (pass or shot) from cell (x0, y0) to (x1, y1), checking each cell on the way for a player of either
/// side who intercepts it. Returns 1 on the first interception, 0 if the ball leaves the pitch or reaches the end.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn trace_move(this: usize, x0: i8, y0: i8, x1: i8, y1: i8, code: i8, a6: u32, a7: u32) -> u8 {
    trace_line_interception_with(this, x0, y0, x1, y1, code, a6, a7, &mut |l, c, d, a, t, b| exe::cm3_match_engine_try_cell_interception(this, l, c, d, a, t, b, 1))
}

/// { `apply_substitutions` } (match_eng.cpp) with the calls that touch things outside the match engine injected (0x6d6f70
/// commentates, `exe::match_man_make_substitutions` and `redo_team` for the staff, 0x897760 writes the captain): applies the marked substitutions
/// (+0x1d) of both sides.
///
/// Whoever is on the pitch (or −3) and marked: with +0x1c he goes off (on the pitch: commentary 0x1f56, `exe::cm3_match_engine_remove_player_from_pitch` with
/// −1 or −2 depending on the side's `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT`, +0x1a = position, +0x19 = −2; with −3: commentary 0x1f57 and `exe::cm3_match_engine_remove_player_from_pitch` with
/// 0) and the minute is written at +0x22 (at most the end of the period); without +0x1c, commentary 0x1f58 by random
/// draw(4) or with +0x55. With +0x55, commentary 0x20f6 (both players and each one's side, `player_side`).
///
/// If there are marked players, except in matches with a human manager who does not delegate (as in 0x6cda20): with
/// `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT` the staff substitutes (`exe::match_man_make_substitutions`); otherwise the team is rebuilt (`redo_team`), and if the captain (`exe::tactics_find_captain_slot`)
/// has left the pitch the best-rated player (`best_rated`) becomes captain (0x897760), `engine::GOALKEEPER`/`engine::GOALKEEPER_SIDE1` are zeroed and the
/// team is recomposed (`exe::cm3_match_engine_get_goalkeeper`). It stores the substitution minute (`engine::LAST_SUBSTITUTION_TICK` + 2 × side), rebuilds the side's strength
/// (`exe::cm3_match_engine_recalc_side_score`) and the marking (`individual_marking`). At the end it zeroes `engine::SUBSTITUTION_PENDING`.
///
/// On the tape, the commentary's 6th argument goes in byte 1 of the 5th (0x6d6f70 reads both as bytes; only byte 0 is
/// checked).
pub(crate) unsafe fn apply_substitutions_with(m: Engine, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    for side in 0..2i8 {
        let lu = side as usize;
        let mut marked = 0u8;
        for k in 0..20 {
            let j = m.player(lu as i8, k);
            let e = j.position();
            if !(e >= 0 || e == -3) || j.injury_pending() == 0 {
                continue;
            }
            marked = marked.wrapping_add(1);
            let name = |p: usize| *((p + match_player::COMMENTARY_ID) as *const u8) as u32;
            if j.injury_forces_off() != 0 {
                if e >= 0 {
                    let a = name(j.addr());
                    call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [event::PLAYER_INJURED_FORCED_OFF, m.addr() as u32, a, exe::match_player_get_side(j) as u32, u32::MAX]);
                    exe::cm3_match_engine_remove_player_from_pitch(m, j, if read_i8(m.addr() + (0x9049 + 0xd0 * lu)) != 0 { -1 } else { -2 });
                    j.set_previous_position(j.position());
                    j.set_position(-2);
                } else {
                    let a = name(j.addr());
                    call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [event::PLAYER_INJURED_SENT_OFF, m.addr() as u32, a, exe::match_player_get_side(j) as u32, u32::MAX]);
                    exe::cm3_match_engine_remove_player_from_pitch(m, j, 0);
                }
                j.set_injury_minute(minute_in_period(m));
            } else if random(4) == 0 || j.injury_culprit() != 0 {
                let a = name(j.addr());
                call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [event::PLAYER_INJURED_GOES_ON, m.addr() as u32, a, exe::match_player_get_side(j) as u32, u32::MAX]);
            }
            let p55 = j.injury_culprit();
            if p55 != 0 {
                let (a5, a3) = (name(p55), name(j.addr()));
                let a6 = exe::match_player_get_side(p55) as u32;
                let a4 = exe::match_player_get_side(j) as u32;
                call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [event::PLAYER_INJURED_BY_OPPONENT, m.addr() as u32, a3, a4, a5 | a6 << 8]);
            }
            j.set_injury_pending((0) as i8);
        }
        if marked == 0 {
            continue;
        }
        let base = Engine(m.addr() + 0xd0 * lu);
        let t = Fixture(m.r#match());
        let club_of = |l: i8| if l == 0 { t.home_club() } else { t.away_club() };
        let p = base.side0_manager();
        let q = *(G_STAFF_COUNT as *const i32);
        if p != Staff(0) && *(p.addr() as *const i32) >= q - 0x10 && *(p.addr() as *const i32) < q && (p.classification() as i8) != 0 && exe::human_manager_is_on_holiday(read_usize(G_HUMAN_MANAGER + 0), p) == 0 {
            if base.side0_manager_tactic_slot() == 0 || exe::database_is_national_team(club_of(side)) != 0 || exe::human_manager_controls_reserve_team(read_usize(G_HUMAN_MANAGER + 0), base.side0_manager()) != 0 {
                continue;
            }
        }
        let staff = base.addr() + engine::MATCH_MANAGERS;
        if base.side0_manager_substitutions_left() != 0 {
            call(FN_MATCH_MAN_MAKE_SUBSTITUTIONS, staff, [0, 0, 0, 0, 0]);
        } else {
            call(FN_MATCH_MAN_REASSIGN_POSITIONS, staff, [0, 0, 0, 0, 0]);
            let main = if side != 0 { t.away_side_mark() } else { t.home_side_mark() as i8  } == 0;
            let v = exe::tactics_find_captain_slot(read_usize(G_TACTICS + 0), club_of(side), main as u32, 0);
            let jv = m.player(side, v as usize);
            if jv.position() < 0 {
                let main = if side != 0 { t.away_side_mark() } else { t.home_side_mark() as i8  } == 0;
                let k = exe::match_man_find_captain_slot(staff);
                call(FN_TACTICS_SET_CAPTAIN_FROM_SLOT, read_usize(G_TACTICS + 0), [club_of(side).addr() as u32, k as u8 as u32, main as u32, 0, 0]);
            }
            *((m.addr() + if side == 0 { 0xf59e } else { 0xf5a2 }) as *mut usize) = 0;
            exe::cm3_match_engine_get_goalkeeper(m, side);
        }
        *((m.addr() as isize + side as isize * 2 + (engine::LAST_SUBSTITUTION_TICK as isize)) as *mut i16) = m.clock();
        exe::cm3_match_engine_recalc_side_score(m, side);
        exe::cm3_match_engine_assign_marking_targets(m);
    }
    m.set_substitution_pending((0) as i8);
}

/// applies both sides' marked substitutions (+0x1d). With +0x1c the player goes off (on the pitch: narrates 0x1f56,
/// `exe::cm3_match_engine_remove_player_from_pitch` with −1 or −2 by `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT`, +0x1a
/// = position and +0x19 = −2; with −3: narrates 0x1f57 and `exe::cm3_match_engine_remove_player_from_pitch` with 0) and
/// the minute goes to +0x22; without +0x1c it narrates 0x1f58 by draw(4) or with +0x55; with +0x55 it narrates 0x20f6
/// with each one's side (`player_side`). With marked players and outside matches with a human manager who doesn't
/// delegate: with `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT` the staff substitute
/// (`exe::match_man_make_substitutions`); otherwise they redo the team (`redo_team`), give the armband
/// (`FN_TACTICS_SET_CAPTAIN_FROM_SLOT`, the best rated from `best_rated`) if the captain
/// (`exe::tactics_find_captain_slot`) went off, clear `engine::GOALKEEPER`/`engine::GOALKEEPER_SIDE1` and recompose
/// (`exe::cm3_match_engine_get_goalkeeper`). Stores the minute (`engine::LAST_SUBSTITUTION_TICK`), redoes the side's
/// strength (`exe::cm3_match_engine_recalc_side_score`) and the marking (`individual_marking`); at the end clears
/// `engine::SUBSTITUTION_PENDING`. Compared through the tape (narration, staff and captain as units); the 6th argument
/// of narration 0x20f6 goes in byte 1 of the 5th (0x6d6f70 reads both as bytes)
/// Original: `apply_substitutions` (0x6d0b60, match_eng.cpp (~1 KB), thiscall).
pub(crate) unsafe extern "thiscall" fn apply_substitutions(m: usize) {
    apply_substitutions_with(Engine(m), &mut |rotina, this, a| {
        match rotina {
            0x6d6f70 => add_match_event(this, [a[0], a[1], a[2], a[3], a[4] & 0xff, (a[4] >> 8) & 0xff, 0]),
            0x6e1aa0 => {
                let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_MATCH_MAN_REASSIGN_POSITIONS);
                f(this);
            }
            0x6e1090 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(FN_MATCH_MAN_MAKE_SUBSTITUTIONS);
                f(this, a[0]);
            }
            _ => {
                let f: unsafe extern "thiscall" fn(usize, usize, i8, u32) -> u32 = core::mem::transmute(FN_TACTICS_SET_CAPTAIN_FROM_SLOT);
                f(this, a[0] as usize, a[1] as u8 as i8, a[2]);
            }
        }
        0
    })
}

/// `0x6d1210` (ret 4, match_eng.cpp) with the calls that change things outside the engine injected: applies the pending
/// incidents (+0x1a3 entries from +0xb1): referee punishment, cards, commentary, team anger, sendings-off and the AI's
/// resulting team changes.
///
/// The injected calls: 0x6d6f70 commentary; inside 0x6cda20 and at the end, `redo_team`/`exe::match_man_make_substitutions` of the staff and 0x897760
/// of the captain.
///
/// On the 1st call (`engine::PUNISHMENT_STATE` = 0) it only prepares `primeiro` (0x716630 with 0) and sets `engine::PUNISHMENT_STATE` = 1 if there are
/// pending ones.
///
/// Then it applies each of the +0x1a3 pending incidents (11 bytes from +0xb1: player, other, severity, code, x): the
/// referee's punishment (`exe::match_official_decide_foul_punishment`, type 1) gives the card; 2 comments 0x1ff9, 3 and 4 (sending-off) comment
/// 0x1ff7/0x1ff8 and mark `engine::SIDE_SENT_OFF` of the side (goalkeeper: table 1); without a card, severity above random(7) + 2 with
/// the player on the pitch comments 0x210a. When commenting, 0x20f5 (random(severity) > random(20)) and 0x2109 come
/// first.
///
/// Outside codes 0x25, 0x2a..0x32, 0x60 and 0x61: by random(9) it comments 0x20df (and 0x20e0 by random(3); types 3 to
/// 6 mark +0x16 and 0x20d9 by random(7)), passes the punishment's weight to the side's players (`exe::match_player_scale_anger`: the player
/// himself, those on the pitch (p + 1) / 2, those off it p / 6 + 0.83) and 0x716e10 (1 on a sending-off); a sending-off
/// removes the player (0x6cda20).
///
/// At the end, for each marked side and outside matches with a human manager who does not delegate: with `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT` the
/// staff change the goalkeeper (`exe::match_man_make_substitutions` with 1), otherwise rebuild the team (`redo_team`), give the armband to the
/// best-rated player (`best_rated`/0x897760), zero `engine::GOALKEEPER`/`engine::GOALKEEPER_SIDE1` and recompose (`exe::cm3_match_engine_get_goalkeeper`); it stores the minute and
/// recomputes strength and marking.
///
/// Ends with +0x1a3 = 0 and `engine::PUNISHMENT_STATE` = 2.
pub(crate) unsafe fn apply_pending_punishments_with(m: Engine, first: usize, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    if m.punishment_state() == 0 {
        call(FN_MATCH_PLAYER_START_FIGHT, first, [0; 5]);
        if m.pending_incident_count() != 0 {
            m.set_punishment_state((1) as i8);
        }
        return;
    }
    let narrate = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32| {
        call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [code, m.addr() as u32, a3, a4, u32::MAX]);
    };
    let mut k = 0i8;
    while k < m.pending_incident_count() {
        let e = Engine((m.addr() as isize + 11 * k as isize) as usize);
        let j = MatchPlayer(e.pending_incidents());
        let table = exe::match_player_get_position(j);
        let mut kind = 1u8;
        let mut weight = 0f32;
        exe::match_official_decide_foul_punishment(m.addr() + engine::REFEREE, j, e.pending_incident_victim(), &mut kind, e.pending_incident_reason(), e.pending_incident_severity(), 0, &mut weight, 0);
        let mark_side = || *((m.addr() as isize + j.side() as isize + (engine::SIDE_SENT_OFF as isize)) as *mut u8) = (table == 1) as u8;
        let code: i32 = match kind as i8 {
            2 => 0x1ff9,
            3 => {
                mark_side();
                0x1ff7
            }
            4 => {
                mark_side();
                0x1ff8
            }
            _ => {
                let r = random(7) + 2;
                if e.pending_incident_severity() as i32 > r && j.position() >= 0 { 0x210a } else { -1 }
            }
        };
        if code != -1 {
            let a = random(e.pending_incident_severity() as i32);
            if a > random(20) {
                narrate(call, event::SILENT_OFF_OFF_OFF, 0, (j.side() == 0) as u32);
            }
            narrate(call, event::REFEREE_CALLS_PLAYER_OVER, j.commentary_id() as u32, (j.side() as u8) as u32);
            narrate(call, code as u32, j.commentary_id() as u32, (j.side() as u8) as u32);
        }
        let v = (e.pending_incident_play() as i32 - 0x25) as u32;
        let skips = v <= 0x3c && matches!(v, 0 | 5..=13 | 0x3b | 0x3c);
        let sent_off = kind == 4 || kind == 3;
        if !skips && code != -1 {
            if random(9) == 0 {
                narrate(call, event::HARSH_DECISION, u32::MAX, (j.side() as u8) as u32);
                if random(3) == 0 {
                    narrate(call, event::REFEREES_A_WANKER, u32::MAX, (j.side() as u8) as u32);
                }
                if matches!(kind, 3..=6) {
                    j.set_sent_off(1);
                    if random(7) == 0 {
                        narrate(call, event::TEAM_ARGUES_WITH_REFEREE, u32::MAX, (j.side() as u8) as u32);
                    }
                }
            }
            let side = j.side();
            for i in 0..20 {
                let p = m.player(side, i).addr();
                if read_usize(p + match_player::STAFF) == 0 {
                    continue;
                }
                let f = if p == j.addr() {
                    weight
                } else if read_i8(p + match_player::POSITION) < 0 {
                    (weight as f64 * 0.16666666666666666 + 0.83) as f32
                } else {
                    ((weight as f64 + 1.0) * 0.5) as f32
                };
                exe::match_player_scale_anger(p, f);
            }
            if sent_off {
                call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, j.addr(), [1, 0, 0, 0, 0]);
                player_left_pitch_with(m, j, 0, call);
            } else {
                call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, j.addr(), [0; 5]);
            }
        } else if sent_off {
            player_left_pitch_with(m, j, 0, call);
        }
        k = k.wrapping_add(1);
    }
    m.set_pending_incident_count((0) as i8);
    for team_side in 0..2i8 {
        let lu = team_side as usize;
        if read_i8(m.addr() + (0x1cb + lu)) != 0 {
            let base = Engine(m.addr() + 0xd0 * lu);
            let t = Fixture(m.r#match());
            let club_of = |l: i8| if l == 0 { t.home_club() } else { t.away_club() };
            let p = base.side0_manager();
            let q = *(G_STAFF_COUNT as *const i32);
            let skips = p != Staff(0) && *(p.addr() as *const i32) >= q - 0x10 && *(p.addr() as *const i32) < q && (p.classification() as i8) != 0 && exe::human_manager_is_on_holiday(read_usize(G_HUMAN_MANAGER + 0), p) == 0
                && (base.side0_manager_tactic_slot() == 0 || exe::database_is_national_team(club_of(team_side)) != 0 || exe::human_manager_controls_reserve_team(read_usize(G_HUMAN_MANAGER + 0), base.side0_manager()) != 0);
            if !skips {
                let staff = base.addr() + engine::MATCH_MANAGERS;
                if base.side0_manager_substitutions_left() != 0 {
                    call(FN_MATCH_MAN_MAKE_SUBSTITUTIONS, staff, [1, 0, 0, 0, 0]);
                } else {
                    call(FN_MATCH_MAN_REASSIGN_POSITIONS, staff, [0, 0, 0, 0, 0]);
                    let main = if team_side != 0 { t.away_side_mark() } else { t.home_side_mark() as i8  } == 0;
                    let k = exe::match_man_find_captain_slot(staff);
                    call(FN_TACTICS_SET_CAPTAIN_FROM_SLOT, read_usize(G_TACTICS + 0), [club_of(team_side).addr() as u32, k as u8 as u32, main as u32, 0, 0]);
                    *((m.addr() + if team_side == 0 { 0xf59e } else { 0xf5a2 }) as *mut usize) = 0;
                    exe::cm3_match_engine_get_goalkeeper(m, team_side);
                }
                *((m.addr() as isize + team_side as isize * 2 + (engine::LAST_SUBSTITUTION_TICK as isize)) as *mut i16) = m.clock();
                exe::cm3_match_engine_recalc_side_score(m, team_side);
                exe::cm3_match_engine_assign_marking_targets(m);
            }
        }
        *((m.addr() + engine::SIDE_SENT_OFF + lu) as *mut u8) = 0;
    }
    m.set_punishment_state((2) as i8);
}

/// { 0x6d1210 } (ret 4, match_eng.cpp): ver `apply_pending_punishments_with`.
// Ports of 0x716630 (prepares) and 0x716e10 (tires): both narrate internally. Tape units only in
// comparison of punishments (0x716e10 also runs inside many other routines).
pub(crate) static RECORD_716: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static START_FIGHT_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_716630: Prologue = Prologue { address: 0x716630, bytes: &[0x83, 0xec, 0x10, 0x53, 0x55] };
pub(crate) static REACT_TO_FOUL_DECISION_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_716E10: Prologue = Prologue { address: 0x716e10, bytes: &[0x83, 0xec, 0x08, 0x53, 0x56] };
pub(crate) static HANDLE_SUSPECTED_DIVE_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_716C90: Prologue = Prologue { address: 0x716c90, bytes: &[0x51, 0x56, 0x8b, 0xf1, 0x57] };

/// Shared gate for the 0x716xxx MATCH_PLAYER calls: runs the original directly, or records it on the open tape as one
/// unit when RECORD_716 is set.
pub(crate) unsafe fn gate_match_player_call(routine: usize, target: usize, p: usize, a1: u32) {
    let o: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(target);
    if !(RECORD_716.load(std::sync::atomic::Ordering::Relaxed) && is_recording()) {
        return o(p, a1);
    }
    call_recording(routine, p, [a1, 0, 0, 0, 0], || {
        o(p, a1);
        0
    });
}
/// Gate for MATCH_PLAYER::start_fight (0x716630): records it on the comparison tape when recording, else just calls it.
pub(crate) unsafe extern "thiscall" fn gate_start_fight(p: usize, a1: u32) {
    gate_match_player_call(0x716630, START_FIGHT_TRAMPOLINE.load(Relaxed), p, a1)
}
/// Gate for MATCH_PLAYER::react_to_foul_decision (0x716e10): records it on the comparison tape when recording, else
/// just calls it.
pub(crate) unsafe extern "thiscall" fn gate_react_to_foul_decision(p: usize, a1: u32) {
    gate_match_player_call(0x716e10, REACT_TO_FOUL_DECISION_TRAMPOLINE.load(Relaxed), p, a1)
}
/// Gate for MATCH_PLAYER::handle_suspected_dive (0x716c90): records it on the comparison tape when recording, else just
/// calls it.
pub(crate) unsafe extern "thiscall" fn gate_handle_suspected_dive(p: usize) {
    let o: unsafe extern "thiscall" fn(usize) = core::mem::transmute(HANDLE_SUSPECTED_DIVE_TRAMPOLINE.load(Relaxed));
    if !(RECORD_716.load(std::sync::atomic::Ordering::Relaxed) && is_recording()) {
        return o(p);
    }
    call_recording(FN_MATCH_PLAYER_HANDLE_SUSPECTED_DIVE, p, [0; 5], || {
        o(p);
        0
    });
}

/// Hook entry for apply_pending_punishments_with: applies each pending incident (+0x1a3 entries of 11 bytes from
/// +0xb1): the referee's punishment gives cards, commentary is added, the discipline weight spreads to the side and
/// sent-off players leave the pitch; then marked sides rebuild the team, captain and marking. Ends with the pending
/// count zeroed and `engine::PUNISHMENT_STATE` = 2.
pub(crate) unsafe extern "thiscall" fn punishments(m: usize, first: usize) {
    apply_pending_punishments_with(Engine(m), first, &mut |rotina, this, a| {
        match rotina {
            0x6d6f70 => add_match_event(this, [a[0], a[1], a[2], a[3], a[4] & 0xff, (a[4] >> 8) & 0xff, 0]),
            0x716630 | 0x716e10 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(rotina);
                f(this, a[0]);
            }
            0x6e1aa0 => {
                let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_MATCH_MAN_REASSIGN_POSITIONS);
                f(this);
            }
            0x6e1090 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(FN_MATCH_MAN_MAKE_SUBSTITUTIONS);
                f(this, a[0]);
            }
            _ => {
                let f: unsafe extern "thiscall" fn(usize, usize, i8, u32) -> u32 = core::mem::transmute(FN_TACTICS_SET_CAPTAIN_FROM_SLOT);
                f(this, a[0] as usize, a[1] as u8 as i8, a[2]);
            }
        }
        0
    })
}

/// `0x6be710` (ret 4, `match_eng.cpp`) with the calls that touch things outside the engine injected (`0x6d6f70`
/// narrates, `0x702050` takes the kick, `0x7109f0` moves the goalkeeper): one step of the penalty shootout by state
/// `+0x8eb3`.
///
/// States 1 and 4 set up (zero the move, save and silence the commentator in `+0x8ea4`, five kicks per side in
/// `+0x8ea1`/`+0x8ea2`, side 1 or the drawn one starts, `0x6be520`) and go to 2 and 5.
///
/// States 2 and 5: with no kicks left comes sudden death (one each, `+0x8ea3`); the taker is the next one in the side's
/// list (`+0x1af` + 11 × side, `+0x8e9f` counts), the goalkeeper is the other side's (`0x6ce110`); it marks who took
/// the kick (`+0x8eda`); the strength comes from random draw(`+0x35` of the player sheet) and the kicks remaining, and
/// grows (× 2.25 with narration 0x2005 when the side needs to score, × 0.75 with 0x2006 when it can decide). With
/// `modo` 3 the kick (`0x700bd0` and `0x702050`) is taken directly; otherwise it positions the taker, the goalkeeper
/// and the others (`0x6f46b0`, `0x7160e0`), the kick direction by strength, and the goalkeeper reacts (`0x714d40`, up
/// to 4 times `0x7109f0`) before the kick. It passes the turn and, once the score is decided (`+0xf5bc` × `+0xf5f2`
/// with the kicks remaining), goes to 3 (mode 4) or 6.
///
/// States 3 and 6 narrate the result (0x2004), write the shootout score into the match (`+0x49`/`+0x4a`) and give the
/// commentator back.
pub(crate) unsafe fn penalty_shootout_step_with(m: Engine, mode: u32, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let narrate = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32| {
        call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [code, m.addr() as u32, a3, a4, u32::MAX]);
    };
    match m.shootout_state() {
        1 | 4 => {
            let commentator = m.commentator() as *mut u8;
            m.set_pending_play_code(0xffff);
            m.set_pending_play_offender(MatchPlayer((0) as usize));
            m.set_pending_play_victim((0) as usize);
            m.set_pending_play_serious(0);
            m.set_pending_play_kind(pending_play::NONE);
            for o in 0x475b..=0x475e {
                *((m.addr() + o) as *mut u8) = 0xff;
            }
            m.set_saved_commentator_flag(*commentator);
            *commentator = 0;
            m.set_shootout_kicking_side((if m.shootout_state() == shootout::YARD35_START { 1 } else { random(2) as u8 }) as i8);
            m.set_ball_transit_ticks((0) as i8);
            for o in [0x477e, 0xf5aa, 0xf5a6, 0xf576, 0xf57a, 0x91de] {
                *((m.addr() + o) as *mut u32) = 0;
            }
            m.set_ball_roll((0) as i8);
            m.set_ball_height(ball_height::ON_GROUND);
            m.set_pass_target_y(0xff);
            m.set_pass_target_x(0xff);
            m.set_pass_power(0);
            m.set_shootout_kicks_left_side1((5) as i8);
            *((m.addr() + engine::SHOOTOUT_KICKS_LEFT) as *mut u8) = 5;
            *((m.addr() + engine::SHOOTOUT_KICKS_TAKEN + 1) as *mut u8) = 0;
            *((m.addr() + engine::SHOOTOUT_KICKS_TAKEN) as *mut u8) = 0;
            let next = if m.shootout_state() == shootout::YARD35_START { 2 } else { 5 };
            exe::cm3_match_engine_choose_shootout_takers(m);
            m.set_shootout_sudden_death((0) as i8);
            m.set_shootout_state((next) as i8);
        }
        2 | 5 => {
            m.set_restart_type(restart::OPEN_PLAY);
            if (m.shootout_kicks_left() as i8) == 0 && m.shootout_kicks_left_side1() == 0 {
                m.set_shootout_kicks_left_side1((1) as i8);
                *((m.addr() + engine::SHOOTOUT_KICKS_LEFT) as *mut u8) = 1;
                m.set_shootout_sudden_death((1) as i8);
            }
            let side = m.shootout_kicking_side();
            let lu = side as isize;
            // fix (DEFEITOS_DO_ORIGINAL 0x6be931): the kick counter is a signed byte; in a very long shoot-out it
            // wrapped and the taker came from a negative `kick % 11` ("match_pl.cpp 4885"); and a human side with
            // fewer than 11 players has -1 in its order. Read unsigned, and an empty place passes to the next taker
            let counter = read_u8(m.addr() + ((0x8e9f + lu) as usize));
            if (counter as i8) < 0 {
                fixed!("0x6be931", "shoot-out kick {} read unsigned", counter);
            }
            let taker = |t: i32| read_i8(m.addr() + ((0x1af + 11 * lu + t as isize) as usize)) as isize;
            let first = counter as i32 % 11;
            let team = (0..11).map(|d| (first + d) % 11).find(|&t| taker(t) >= 0).unwrap_or(first);
            if team != first {
                fixed!("0x6be931", "shoot-out order place {} empty: taker of place {}", first, team);
            }
            let who = taker(team);
            let j = m.player(lu as i8, who as usize);
            let goal = exe::cm3_match_engine_get_goalkeeper(m, (side == 0) as i8);
            *((m.addr() + (0x8e9f + lu) as usize) as *mut u8) = read_i8(m.addr() + ((0x8e9f + lu) as usize)).wrapping_add(1) as u8;
            exe::match_player_set_action_delay(j, 0);
            exe::match_player_set_action_delay(goal, 0);
            *((m.addr() as isize + (j.side_index() as i8) as isize + 20 * lu + (engine::SHOOTOUT_TAKEN as isize)) as *mut u8) = 1;
            call(FN_MATCH_PLAYER_TAKE_POSSESSION, j.addr(), [0; 5]);
            m.set_ball_height(ball_height::ON_GROUND);
            let restam = read_i8(m.addr() + ((0x8ea1 + lu) as usize)) as i32;
            let r = random(j.player().one_on_ones() as i32);
            let mut strength = (0xc8 - r.wrapping_mul(restam + 4)) << 1;
            let goals = |l: isize| *((m.addr() as isize + (engine::SIDE_STATS as isize) + (side_stats::SIZE as isize) * l) as *const u8) as i32;
            let other = (side == 0) as isize;
            let (meus, deles) = (goals(lu), goals(other));
            let factor = if deles > meus + restam - 1 {
                if m.shootout_sudden_death() == 0 {
                    narrate(call, event::NEEDS_TO_SCORE, j.commentary_id() as u32, side as u8 as u32);
                }
                Some(2.25)
            } else if meus + 1 > read_i8(m.addr() + ((0x8ea1 + other) as usize)) as i32 + deles {
                if m.shootout_sudden_death() == 0 {
                    narrate(call, event::SCORE_TO_WIN, j.commentary_id() as u32, side as u8 as u32);
                }
                Some(0.75)
            } else {
                None
            };
            if let Some(f) = factor {
                strength = strength.wrapping_add(random(ftol(strength as f64 * f)));
            }
            let (mut kind, mut som) = (0x33i8, 0u16);
            if mode as u8 == 3 {
                let v = exe::match_player_get_shot_score(j, &mut kind, &mut som) as i16 as i32;
                let r = random(strength);
                call(FN_MATCH_PLAYER_TAKE_SHOT, j.addr(), [kind as u8 as u32, v.wrapping_sub(r) as u32, som as u32, 3, 0]);
            } else {
                let (dir, a_j, a_g, a_o) = if side == 0 { (0u16, 7u32, (4u32, 0xbu32), (0u32, 0u32)) } else { (0xb4, 4, (4, 0), (8, 0xb)) };
                j.set_facing((dir) as i16);
                let mut v = 4u8;
                if j.weak_foot_deficit() > 3 {
                    let s2 = random(2) as u8;
                    v = if (j.preferred_foot() == 0) == (side == 0) { 4u8.wrapping_sub(s2) } else { s2.wrapping_add(4) };
                }
                call(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL, j.addr(), [v as u32, a_j, 0, 0, 0]);
                call(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL, goal, [a_g.0, a_g.1, 0, 0, 0]);
                let _base = m.addr() + engine::PLAYERS;
                for k in 0..20 {
                    for p in [m.player(0, k).addr(), m.player(1, k).addr()] {
                        if p != j.addr() && p != goal && read_i8(p + match_player::POSITION) >= 0 {
                            call(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL, p, [a_o.0, a_o.1, 0, 0, 0]);
                            exe::match_player_set_action_delay(p, 10);
                        }
                    }
                }
                let c = (0xc8 - random(strength)) as i16;
                j.set_ball_control(c.clamp(-0xc8, 0xc8));
                let mut defendeu = 0u8;
                let mut vezes = 0i8;
                loop {
                    call(FN_MATCH_PLAYER_CHOOSE_DEFENSIVE_OFF_BALL_MOVE, goal, [0; 5]);
                    let active = m.restart_type() == restart::OPEN_PLAY && (m.ball_height() as u8) != ball_height::HELD_BY_GOALKEEPER as u8;
                    if active {
                        defendeu = call(FN_MATCH_PLAYER_DECIDE_BALL_ACTION, j.addr(), [4, 0, 0, 0, 0]) as u8;
                    }
                    exe::match_player_add_action_delay(j, 0xff);
                    exe::match_player_add_action_delay(goal, 0xff);
                    if !(m.restart_type() == restart::OPEN_PLAY && (m.ball_height() as u8) != ball_height::HELD_BY_GOALKEEPER as u8) {
                        break;
                    }
                    let n = vezes;
                    vezes = vezes.wrapping_add(1);
                    if n >= 4 || defendeu != 0 || m.ball_holder() != j {
                        break;
                    }
                }
                if m.ball_holder() == j && m.restart_type() == restart::OPEN_PLAY && (m.ball_height() as u8) != ball_height::HELD_BY_GOALKEEPER as u8 {
                    kind = -1;
                    let v = exe::match_player_get_shot_score(j, &mut kind, &mut som) as i16 as i32;
                    call(FN_MATCH_PLAYER_TAKE_SHOT, j.addr(), [kind as u8 as u32, v as u32, som as u32, 4, 0]);
                }
            }
            *((m.addr() + (0x8ea1 + lu) as usize) as *mut u8) = read_i8(m.addr() + ((0x8ea1 + lu) as usize)).wrapping_sub(1) as u8;
            m.set_shootout_kicking_side(((side == 0) as u8) as i8);
            let (g0, g1) = (m.side_stats() as i32, *((m.addr() + engine::SIDE_STATS + 0x36) as *mut u8) as i32);
            if g0 > m.shootout_kicks_left_side1() as i32 + g1 || g1 > (m.shootout_kicks_left() as i8) as i32 + g0 {
                m.set_shootout_state((if mode as u8 == 4 { 3 } else { 6 }) as i8);
            }
        }
        3 | 6 => {
            narrate(call, event::WIN_THE_SHOOTOUT, u32::MAX, (m.side_stats() <= *((m.addr() + engine::SIDE_STATS + 0x36) as *mut u8)) as u32);
            let game = Fixture(m.r#match());
            game.set_home_penalties((m.side_stats()) as i8);
            game.set_away_penalties((*((m.addr() + engine::SIDE_STATS + 0x36) as *mut u8)) as i8);
            m.set_shootout_state(shootout::NONE);
            *(m.commentator() as *mut u8) = m.saved_commentator_flag();
        }
        _ => {}
    }
}

/// One step of the penalty shoot-out in mode `modo` (taker and keeper chosen and positioned, shot power and keeper
/// reaction, score and end of shoot-out); thin wrapper over penalty_shootout_step_with with the real calls.
pub(crate) unsafe extern "thiscall" fn penalties(m: usize, mode: u32) {
    penalty_shootout_step_with(Engine(m), mode, &mut |rotina, this, a| match rotina {
        0x6d6f70 => {
            add_match_event(this, [a[0], a[1], a[2], a[3], a[4] & 0xff, (a[4] >> 8) & 0xff, 0]);
            0
        }
        0x702050 => {
            let f: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, u32) = core::mem::transmute(FN_MATCH_PLAYER_TAKE_SHOT);
            f(this, a[0], a[1], a[2], a[3], 0, 0);
            0
        }
        0x6f46b0 => {
            let f: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL);
            f(this, a[0], a[1]);
            0
        }
        0x6f0630 | 0x714d40 => {
            let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(rotina);
            f(this);
            0
        }
        _ => {
            let f: unsafe extern "thiscall" fn(usize, u32) -> u8 = core::mem::transmute(FN_MATCH_PLAYER_DECIDE_BALL_ACTION);
            f(this, a[0]) as u32
        }
    })
}

/// `apply_foul` (match_eng.cpp) with the calls that touch things outside the engine injected (0x6d6f70 commentates,
/// 0x716e10 tires): applies the pending incident at `engine::PENDING_PLAY_KIND`, clears it and returns 1; 0 if none or discarded.
///
/// Fields: type; `engine::PENDING_PLAY_OFFENDER` who committed it, `engine::PENDING_PLAY_VICTIM` who suffered it, `engine::PENDING_PLAY_X`/`engine::PENDING_PLAY_Y` where, `engine::PENDING_PLAY_REASON`/`engine::PENDING_PLAY_SEVERITY`/`engine::PENDING_PLAY_SERIOUS` for
/// the punishment, `engine::PENDING_PLAY_CODE` the code. No type returns 0. With a set piece in progress (`engine::RESTART_TYPE`) and the incident from
/// the side that already had the advantage (`engine::POSSESSION_SIDE`) behind the marked position (`engine::BALL_Y`), it discards the incident and
/// returns 0; otherwise commentates 0x20f0.
///
/// Type 8: commentates 0x20ee, counts on the side's score (`engine::OFFSIDES`) and on the player (+0x13) and marks set piece 7.
/// Without a victim, the foul punishment (`exe::match_official_decide_booking`) and commentary 0x20fb; with one, the incident punishment (`exe::match_official_decide_foul_punishment`)
/// and commentary by code `engine::PENDING_PLAY_CODE` (0x20fc to 0x2107).
///
/// The returned type picks the card (0x1ff9 yellow, 0x1ff7/0x1ff8 red, 0x1ff5 or 0x1ff6 depending on the case, 0x210a
/// by severity against random(7) + 2). Type 7 and set piece 7; near the opposing area (`engine::PENDING_PLAY_X` from 2 to 6 and `engine::PENDING_PLAY_Y`
/// in the goal band) a penalty (5, 0x1f7a, -500 in +0x35 of the victim or the offender); otherwise a free kick (6,
/// 0x1f79).
///
/// With a card: 1 in 4 commentates 0x2109 (and 0x20f5 by severity), commentates the card, and a sending-off removes the
/// player (0x6cda20). Outside the set-piece codes, 1 in 9 commentates 0x20df (1 in 3 also 0x20e0) and, with a
/// sending-off or penalty, marks +0x16 of the offender (1 in 7 commentates 0x20d9); the offender's team is worn down by
/// the punishment's weight (`exe::match_player_scale_anger`: the offender himself by the weight, those outside p / 6 + 0.83, the others (p +
/// 1) / 2) and the offender tires (0x716e10). Clears the incident and returns 1.
pub(crate) unsafe fn apply_pending_foul_with(m: Engine, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) -> u8 {
    let zero = |p: MatchPlayer| (p.side() == 0) as u32;
    let narrate = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32| {
        call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [code, m.addr() as u32, a3, a4, a5]);
    };
    let clear = || {
        m.set_pending_play_code(0xffff);
        m.set_pending_play_offender(MatchPlayer(0));
        m.set_pending_play_victim(0);
        m.set_pending_play_serious(0);
        m.set_pending_play_kind(pending_play::NONE);
        for o in 0x475b..=0x475e {
            write_u8(m.addr() + o, 0xff);
        }
    };
    if (m.pending_play_kind() as u8) == pending_play::NONE as u8 {
        return 0;
    }
    if (m.restart_type() as u8) != restart::OPEN_PLAY as u8 {
        let side = m.pending_play_offender().side();
        if m.possession_side() as i32 == (side == 0) as i32 {
            let (marcada, aqui) = (m.ball_y(), m.pending_play_y());
            if (aqui < marcada && side == 1) || (marcada < aqui && side == 0) {
                clear();
                return 0;
            }
        }
        narrate(call, event::RESTART_PREVIOUS_INCIDENT, u32::MAX, side as u8 as u32, u32::MAX);
    }
    let j = m.pending_play_offender();
    if (m.pending_play_kind() as u8) == pending_play::OFFSIDE as u8 {
        narrate(call, event::RESTART_OFFSIDE_PAST_TENSE, j.commentary_id() as u32 , (j.side() as u8) as u32 , u32::MAX);
        let j = m.pending_play_offender();
        let scoreboard = (m.addr() as isize + j.side() as isize * 0x36 + (engine::OFFSIDES as isize)) as *mut u8;
        *scoreboard = (*scoreboard).wrapping_add(1);
        j.set_offsides((j.offsides() as u32).wrapping_add(1) as u8);
        m.set_ball_x(((m.pending_play_x() as u8)) as i8);
        m.set_ball_y(((m.pending_play_y() as u8)) as i8);
        m.set_restart_type(restart::INDIRECT_FREE_KICK);
        m.set_possession_side((zero(j) as u8) as i8);
        m.set_ball_holder(MatchPlayer((0) as usize));
        clear();
        return 1;
    }
    if j.is_null() {
        clear();
        return 1;
    }
    let sofreu = m.pending_play_victim() != 0;
    let mut weight = 0f32;
    if !sofreu {
        exe::match_official_decide_booking(m.addr() + engine::REFEREE, j, (m.addr() + engine::PENDING_PLAY_KIND) as *mut u8 , m.pending_play_reason(), m.pending_play_severity(), m.pending_play_serious(), &mut weight);
        let j = m.pending_play_offender();
        narrate(call, event::HAND_BALL_PAST_TENSE, j.commentary_id() as u32 , (j.side() as u8) as u32 , u32::MAX);
    } else {
        exe::match_official_decide_foul_punishment(m.addr() + engine::REFEREE, j, m.pending_play_victim(), (m.addr() + engine::PENDING_PLAY_KIND) as *mut u8 , m.pending_play_reason(), m.pending_play_severity(), m.pending_play_serious(), &mut weight, 0);
        let code = match m.pending_play_code() as i16  {
            1 => 0x2104,
            0xc => 0x2107,
            0x13 | 0x21 => 0x2101,
            0x15 => 0x2103,
            0x22 => 0x2105,
            0x29 => 0x2102,
            0x2a => 0x20fe,
            0x2b => 0x20ff,
            0x2c => 0x2100,
            0x2d => 0x20fd,
            0x2e => 0x2106,
            _ => 0x20fc,
        };
        let (j, v) = (m.pending_play_offender(), m.pending_play_victim());
        narrate(call, code, j.commentary_id() as u32 , (j.side() as u8) as u32 , (read_u8(v + match_player::COMMENTARY_ID) as u32) | (read_u8(v + match_player::SIDE) as u32) << 8);
    }
    let kind = (m.pending_play_kind() as u8) as i8;
    let card: i32 = match kind {
        2 => 0x1ff9,
        3 => 0x1ff7,
        4 => 0x1ff8,
        6 if !sofreu => 0x1ff5,
        5 if sofreu => 0x1ff6,
        _ => {
            if m.pending_play_severity() as i32 > random(7) + 2 { 0x210a } else { -1 }
        }
    };
    let sound: u32;
    if (m.pending_play_kind() as u8) == pending_play::INDIRECT_OFFENCE as u8 {
        sound = 0x1f79;
        m.set_restart_type(restart::INDIRECT_FREE_KICK);
    } else {
        let (x, y) = (m.pending_play_x(), m.pending_play_y());
        let area = (2..=6).contains(&x) && if m.pending_play_offender().side() == 1 { (10..=11).contains(&y) } else { (0..=1).contains(&y) };
        if area {
            m.set_restart_type(restart::PENALTY);
            let who = MatchPlayer(if sofreu { m.pending_play_victim() } else { m.pending_play_offender().addr() });
            m.set_fouled_player(if sofreu { who.addr() } else { 0 });
            let d = (who.addr() + match_player::MATCH_RATING) as *mut i16;
            *d = (*d).wrapping_sub(500);
            sound = 0x1f7a;
        } else {
            sound = 0x1f79;
            m.set_restart_type(restart::FREE_KICK);
        }
    }
    m.set_ball_y(((m.pending_play_y() as u8)) as i8);
    m.set_ball_x(((m.pending_play_x() as u8)) as i8);
    m.set_ball_holder(MatchPlayer((0) as usize));
    m.set_possession_side((zero(m.pending_play_offender()) as u8) as i8);
    if sound == 0x1f7a {
        let a4 = if sofreu { read_u8((m.pending_play_victim()) + match_player::SIDE) as u32  } else { zero(m.pending_play_offender()) };
        narrate(call, event::RESTART_PENALTY, u32::MAX, a4, u32::MAX);
    }
    if card >= 0 {
        if random(4) == 0 {
            let a = random(m.pending_play_severity() as i32);
            if a > random(0x14) {
                narrate(call, event::SILENT_OFF_OFF_OFF, 0, 0, u32::MAX);
            }
            let j = m.pending_play_offender();
            narrate(call, event::REFEREE_CALLS_PLAYER_OVER, j.commentary_id() as u32 , (j.side() as u8) as u32 , u32::MAX);
        }
        let j = m.pending_play_offender();
        narrate(call, card as u32, j.commentary_id() as u32 , (j.side() as u8) as u32 , u32::MAX);
        if matches!(m.pending_play_kind() as u8 , 3..=6) {
            player_left_pitch_with(m, m.pending_play_offender(), 0, call);
        }
    }
    if sound != 0x1f7a {
        let a4 = if sofreu { read_u8((m.pending_play_victim()) + match_player::SIDE) as u32  } else { zero(m.pending_play_offender()) };
        narrate(call, sound, u32::MAX, a4, u32::MAX);
    }
    // the set-piece codes (0x25, 0x2a to 0x32, 0x60 and 0x61) stop here
    let k = ((m.pending_play_code() as i8) as i32 - 0x25) as u32;
    if k <= 0x3c && matches!(k, 0 | 5..=13 | 0x3b | 0x3c) {
        clear();
        return 1;
    }
    // without the fouled player, the raw side of the offender; with him, ”lado == 0” (0x20df by the fouled player’s side)
    let side_of = |p: MatchPlayer| if sofreu { zero(p) } else { (p.side() as u8) as u32  };
    if random(9) == 0 {
        narrate(call, event::HARSH_DECISION, u32::MAX, side_of(if sofreu { MatchPlayer(m.pending_play_victim()) } else { m.pending_play_offender() }), u32::MAX);
        if random(3) == 0 {
            narrate(call, event::REFEREES_A_WANKER, u32::MAX, side_of(m.pending_play_offender()), u32::MAX);
        }
        if matches!(m.pending_play_kind() as u8 , 3..=6) || sound == 0x1f7a {
            m.pending_play_offender().set_sent_off(1);
            if random(7) == 0 {
                narrate(call, event::TEAM_ARGUES_WITH_REFEREE, u32::MAX, side_of(m.pending_play_offender()), u32::MAX);
            }
        }
    }
    let j = m.pending_play_offender();
    let side = j.side();
    for i in 0..20 {
        let p = m.player(side, i).addr();
        if read_usize(p + match_player::STAFF) == 0 {
            continue;
        }
        let f = if p == j.addr() {
            weight
        } else if read_i8(p + match_player::POSITION) < 0 {
            (weight as f64 * 0.16666666666666666 + 0.83) as f32
        } else {
            ((weight as f64 + 1.0) * 0.5) as f32
        };
        exe::match_player_scale_anger(p, f);
    }
    call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, m.pending_play_offender().addr(), [0; 5]);
    clear();
    1
}

/// applies the pending incident in `engine::PENDING_PLAY_KIND` (type; `engine::PENDING_PLAY_OFFENDER` who committed it, `engine::PENDING_PLAY_VICTIM` who suffered it, `engine::PENDING_PLAY_X`/`engine::PENDING_PLAY_Y`
/// where, `engine::PENDING_PLAY_CODE` the code). With no type it returns 0; with a set piece under way and the incident behind the marked
/// position (`engine::BALL_Y`) of the side that had the advantage, it discards it and returns 0 (otherwise it narrates 0x20f0).
/// Type 8: narrates 0x20ee, counts in the side's score (`engine::OFFSIDES`) and the player's (+0x13), set piece 7. With no victim:
/// foul punishment (`exe::match_official_decide_booking`) and 0x20fb; with one: incident punishment (`exe::match_official_decide_foul_punishment`) and narration by code (0x20fc to
/// 0x2107). The returned type picks the card (0x1ff5 to 0x1ff9, or 0x210a by severity); near the opponent's box it
/// becomes a penalty (`engine::RESTART_TYPE` = 5, 0x1f7a, −500 in +0x35), otherwise a free kick (6, 0x1f79). With a card, 1 in 4
/// narrates 0x2109 (and 0x20f5), narrates the card and a sending-off takes the player off (0x6cda20). Outside the
/// set-piece codes: narrations 0x20df/0x20e0/0x20d9 by draw, the offender's team wears down by the punishment weight
/// (`exe::match_player_scale_anger`) and the offender tires (0x716e10). Clears the incident and returns 1. Compared through the tape:
/// narration and tiring (0x716e10) are units
/// Original: `apply_foul` (0x6bac40, match_eng.cpp (~3.2 KB), thiscall, returns al).
pub(crate) unsafe extern "thiscall" fn apply_foul(m: usize) -> u8 {
    apply_pending_foul_with(Engine(m), &mut |rotina, this, a| {
        match rotina {
            0x6d6f70 => add_match_event(this, [a[0], a[1], a[2], a[3], a[4] & 0xff, (a[4] >> 8) & 0xff, 0]),
            0x716e10 | 0x6e1090 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(rotina);
                f(this, a[0]);
            }
            0x6e1aa0 => {
                let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_MATCH_MAN_REASSIGN_POSITIONS);
                f(this);
            }
            _ => {
                let f: unsafe extern "thiscall" fn(usize, usize, i8, u32) -> u32 = core::mem::transmute(FN_TACTICS_SET_CAPTAIN_FROM_SLOT);
                f(this, a[0] as usize, a[1] as u8 as i8, a[2]);
            }
        }
        0
    })
}

/// { 0x6c9cd0 } (ret 8, match_eng.cpp) with the calls that touch things outside the match engine injected (0x6d6f70
/// commentates, 0x716e10 tires, `exe::cm3_match_engine_ball_out_of_play` ball out, `take_ball` ball control, `decide_player` the winner's next action; and those
/// inside the injury, the save and leaving the pitch): the loose ball at square (x, y) contested by the challengers of
/// both sides.
///
/// Challengers come from `exe::cm3_match_engine_get_opposition_challenge` (action 0x15, the rating corrected by the angle of the direction against `engine::BALL_DIRECTION`).
/// Off the pitch: ball out (`exe::cm3_match_engine_ball_out_of_play`). With no challenger, it stores the square and returns 0. The one with the higher
/// rating wins; the injury in the 50-50 (0x6cfe10) comes right away.
///
/// With both, the referee looks at the winner's foul (`exe::match_official_judge_tackle`, +4 of stamina before; 0x2168 in the area with `engine::LIVE_MATCH`)
/// and then the loser's; with no foul, `exe::match_official_check_foul` (action "playing on") may give one. A foul given goes to `engine::PENDING_PLAY_KIND`
/// (pending action) when random draw(distance to goal × 10 + 2) == 0 with no risk, or is punished at once (`exe::match_official_decide_foul_punishment` /
/// `exe::match_official_decide_booking`): commentary by action (0x1fe8 to 0x1ff4), card, set piece 7, penalty (5) or free kick (6), sending-off
/// (0x6cda20), the usual commentary, the offending side wears down (`exe::match_player_scale_anger`) and the offender tires; the special
/// actions come before the wear.
///
/// With no foul, the clean contest: in action 1 the goalkeeper save (0x70d430, which may end it); with both, commentary
/// by the reading (+0xad: 0x2164, 0x214f or 0x1f5d), it counts attempts (+7, +8, +9 with danger) and changes stamina.
/// The winner marks the action, turns towards the play (`exe::match_player_set_facing_direction`), controls the ball (`take_ball`) with +0x19c = rating −
/// the other's rating − 225 (±200), the loser adds the challenge's second byte to +0x2b (`exe::match_player_add_action_delay`) and the winner
/// carries on (`decide_player`). Returns the winner.
///
/// The mark is set in the advantage before `exe::match_official_judge_tackle` (which only writes 0 or 1).
pub(crate) const NO_ANSWER_MARK: u8 = 0xa5;
/// A disputa em andamento leu a vantagem sem resposta do juiz (lixo da pilha na original).
pub(crate) static ADVANTAGE_UNANSWERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Divergencias da disputa explicadas pelo lixo da pilha (contadas a parte, nao como divergencia).
pub(crate) static CONTEST_STACK_GARBAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Contest for the ball at (x, y) with outside calls injected: picks the challengers of both sides, judges tackle and
/// foul through the referee, narrates and applies the outcome; returns the winner [inference].
pub(crate) unsafe fn tackle_contest_with(m: Engine, x: i8, y: i8, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) -> usize {
    let zero = |p: MatchPlayer| (p.side() == 0) as u32;
    let narrate = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32| {
        call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [code, m.addr() as u32, a3, a4, a5]);
    };
    let special = |l: i8| {
        let k = (l as i32 - 0x25) as u32;
        k <= 0x3c && matches!(k, 0 | 5..=13 | 0x3b | 0x3c)
    };
    if x < 0 || y < 0 || x >= 9 || y >= 12 {
        covered!("contest out of play");
        call(FN_CM3_MATCH_ENGINE_BALL_OUT_OF_PLAY, m.addr(), [((m.last_possession_side() as u8) as u32), 0, 0, 0, 0]);
        return 0;
    }
    // the challengers of both sides; the rating (word, zero-extended) corrected by the angle
    let side_of = |side: i8, a: &mut u8, bb: &mut u8, lance: &mut i8, arr: &mut i8| -> (usize, i32) {
        let mut rating = 0i16;
        let e = exe::cm3_match_engine_get_opposition_challenge(m, 0, side, 0x15, a, bb, &mut rating, lance, arr, 0);
        let mut v = rating as u16 as i32;
        if e != 0 {
            let mut d = (exe::match_player_get_facing_angle(e) as i16 as i32 - (m.ball_direction() as i16) as i32).abs();
            if d as i16 > 0xb4 {
                d = 0x168 - d;
            }
            v = v + d * 2 - 0x168;
        }
        (e, v)
    };
    let (mut a1, mut b1, mut lance1, mut arr1) = (0u8, 0u8, -1i8, 0i8);
    let (mut a0, mut b0, mut lance0, mut arr0) = (0u8, 0u8, -1i8, 0i8);
    let (e1, nota1) = side_of(1, &mut a1, &mut b1, &mut lance1, &mut arr1);
    let (e0, nota0) = side_of(0, &mut a0, &mut b0, &mut lance0, &mut arr0);
    let (wv, l, lance_w, lance_l, nota_w, nota_l, arr_w, arr_l, b_w) = if nota1 as i16 > nota0 as i16 {
        (e1, e0, lance1, lance0, nota1, nota0, arr1, arr0, b1)
    } else {
        (e0, e1, lance0, lance1, nota0, nota1, arr0, arr1, b0)
    };
    if wv == 0 {
        covered!("contest without challenger");
        m.set_ball_x((x as u8) as i8);
        m.set_ball_y((y as u8) as i8);
        m.set_passer((0) as usize);
        return 0;
    }
    tackle_injury_with(m, MatchPlayer(wv), lance_w as i16, l, lance_l as i16, 0, call);
    let arb = m.addr() + engine::REFEREE;
    let (mut card, mut grav, mut vantagem) = (0u8, 0i8, 0u8);
    let mut kind: u8;
    let mut weight = 0f32;
    // the awarded foul stays pending (+0x475a) if there is none yet
    let pendente = |kind: u8, lance: i8, who: usize, other: usize, card: u8, grav: i8| {
        covered!("contest pending foul");
        if m.pending_play_offender().is_null() {
            m.set_pending_play_code((lance as i16) as u16);
            m.set_pending_play_kind((kind) as i8);
            m.set_pending_play_x((x as u8) as i8);
            m.set_pending_play_offender(MatchPlayer(who));
            m.set_pending_play_victim(other);
            m.set_pending_play_serious(0);
            m.set_pending_play_y((y as u8) as i8);
            m.set_pending_play_reason((card) as i8);
            m.set_pending_play_severity((grav as u8) as i8);
        }
    };
    let punish_now = |d: usize| random(ftol(exe::match_player_distance_to_opponent_goal(d) as f64 * 10.0 + 2.0)) != 0;
    // mode 1: foul by the winner on the loser; 2: by the loser on the winner; 3: only one challenger
    let mut punished: Option<(u8, usize, usize)> = None;
    'faltas: {
        if l != 0 {
            write_i16(wv + match_player::MATCH_RATING, read_i16(wv + match_player::MATCH_RATING).wrapping_add(4));
            // 0x6e9820 may exit before writing the advantage (foul in the area, impatient referee): the
            // the original then reads what was left on the stack; the copy uses 0 (Lucas’s decision, 14/10/2026)
            vantagem = NO_ANSWER_MARK;
            kind = exe::match_official_judge_tackle(arb, wv, l, lance_w, -1, &mut card, &mut grav, &mut vantagem);
            if vantagem == NO_ANSWER_MARK {
                covered!("contest advantage without reply");
                ADVANTAGE_UNANSWERED.store(true, std::sync::atomic::Ordering::Relaxed);
                vantagem = 0;
            }
            if m.live_match() != 0 && (exe::match_player_is_in_penalty_area(wv, read_i8(wv + match_player::SIDE) as u8) as u32) as u8 != 0
                && (special(lance_w) || vantagem != 0 || random(read_i16(wv + match_player::MATCH_TEMPER) as i32) < -10)
                && random(3) != 0
            {
                narrate(call, event::PENALTY_CLAIM_SOUND, read_u8(wv + match_player::COMMENTARY_ID) as u32 , read_u8(wv + match_player::SIDE) as u32 , u32::MAX);
            }
            if kind != 0 {
                covered!("contest foul by the winner");
                if punish_now(wv) || arr_w != 0 {
                    exe::match_official_decide_foul_punishment(arb, wv, l, &mut kind, card as i8, grav, arr_w as u8, &mut weight, 0);
                    if kind != 0 {
                        punished = Some((1, wv, l));
                        break 'faltas;
                    }
                } else {
                    pendente(kind, lance_w, wv, l, card, grav);
                }
            } else {
                kind = exe::match_official_check_foul(arb, wv, lance_w as i16 as u16, &mut card, &mut grav as *mut i8 as *mut u8);
                if kind != 0 {
                    if random(10) != 0 {
                        exe::match_official_decide_booking(arb, wv, &mut kind, card as i8, grav, 0, &mut weight);
                        if kind != 0 {
                            punished = Some((1, wv, l));
                            break 'faltas;
                        }
                    } else {
                        pendente(kind, lance_w, wv, 0, card, grav);
                    }
                }
            }
            kind = exe::match_official_judge_tackle(arb, l, wv, lance_l, -1, &mut card, &mut grav, &mut vantagem);
            if kind != 0 {
                covered!("contest foul by the loser");
                if punish_now(l) || arr_l != 0 {
                    exe::match_official_decide_foul_punishment(arb, l, wv, &mut kind, card as i8, grav, arr_l as u8, &mut weight, 0);
                    if kind != 0 {
                        punished = Some((2, l, wv));
                    }
                } else {
                    pendente(kind, lance_l, l, wv, card, grav);
                }
            } else {
                kind = exe::match_official_check_foul(arb, l, lance_l as i16 as u16, &mut card, &mut grav as *mut i8 as *mut u8);
                if kind != 0 {
                    if random(10) != 0 {
                        exe::match_official_decide_booking(arb, l, &mut kind, card as i8, grav, 0, &mut weight);
                        if kind != 0 {
                            punished = Some((2, l, wv));
                        }
                    } else {
                        pendente(kind, lance_l, l, 0, card, grav);
                    }
                }
            }
        } else {
            covered!("contest only one challenger");
            kind = exe::match_official_check_foul(arb, wv, lance_w as i16 as u16, &mut card, &mut grav as *mut i8 as *mut u8);
            if kind != 0 {
                if random(10) != 0 {
                    exe::match_official_decide_booking(arb, wv, &mut kind, card as i8, grav, 0, &mut weight);
                    if kind != 0 {
                        punished = Some((3, wv, 0));
                    }
                } else {
                    pendente(kind, lance_w, wv, 0, card, grav);
                }
            }
        }
    }
    if let Some((modo, f, v)) = punished {
        covered!(["", "contest punida modo 1", "contest punida modo 2", "contest punida modo 3"][modo as usize]);
        let lance = if modo == 2 { lance_l } else { lance_w };
        // the foul commentary by the move of whoever committed it
        let code = if modo == 3 {
            0x1fe8
        } else {
            match lance {
                1 => 0x1ff1,
                0xc => 0x1ff4,
                0x15 => 0x1ff0,
                0x25 => 0x1fe8,
                0x2e => 0x1ff3,
                _ => 0x1fe9,
            }
        };
        if code == 0x1fe8 {
            narrate(call, code, read_u8(f + match_player::COMMENTARY_ID) as u32 , read_u8(f + match_player::SIDE) as u32 , u32::MAX);
        } else {
            narrate(call, code, read_u8(f + match_player::COMMENTARY_ID) as u32 , read_u8(f + match_player::SIDE) as u32 , (read_u8(v + match_player::COMMENTARY_ID) as u32) | (read_u8(v + match_player::SIDE) as u32) << 8);
        }
        let colour: i32 = match kind {
            2 => 0x1ff9,
            3 => 0x1ff7,
            4 => 0x1ff8,
            5 if modo != 3 => 0x1ff6,
            6 => 0x1ff5,
            _ => {
                if grav as i32 > random(7) + 2 { 0x210a } else { -1 }
            }
        };
        // the narrated side: in mode 1 that of who conceded (raw); in the others, ”who scored is on side 0”
        let side_narrated = if modo == 1 { read_u8(v + match_player::SIDE) as u32  } else { zero(MatchPlayer(f)) };
        let sound: u32;
        if kind == 7 {
            sound = 0x1f79;
            m.set_restart_type(restart::INDIRECT_FREE_KICK);
        } else if (exe::match_player_is_in_penalty_area(f, read_i8(f + match_player::SIDE) as u8) as u32) as u8 != 0 {
            if colour == -1 {
                match random(4) {
                    0 => narrate(call, event::PENALTY_APPEAL_TURNED_BUT_GIVEN_BY_LINESMAN, u32::MAX, side_narrated, u32::MAX),
                    1 => narrate(call, event::PENALTY_APPEAL_GIVEN_ALSO_BY_LINESMAN, u32::MAX, side_narrated, u32::MAX),
                    _ => {}
                }
            }
            covered!("contest penalty");
            sound = 0x1f7a;
            m.set_restart_type(restart::PENALTY);
            m.set_fouled_player(v);
            write_i16(f + match_player::MATCH_RATING, read_i16(f + match_player::MATCH_RATING).wrapping_sub(500));
        } else {
            sound = 0x1f79;
            m.set_restart_type(restart::FREE_KICK);
        }
        m.set_ball_x((x as u8) as i8);
        m.set_ball_y((y as u8) as i8);
        m.set_possession_side((zero(MatchPlayer(f)) as u8) as i8);
        m.set_ball_holder(MatchPlayer((0) as usize));
        if sound == 0x1f7a {
            narrate(call, event::RESTART_PENALTY, u32::MAX, side_narrated, u32::MAX);
        }
        let sent_off = matches!(kind, 3..=6);
        if colour > -1 {
            if random(4) == 0 {
                let a = random(grav as i32);
                if a > random(0x14) {
                    narrate(call, event::SILENT_OFF_OFF_OFF, 0, 0, u32::MAX);
                }
                narrate(call, event::REFEREE_CALLS_PLAYER_OVER, read_u8(f + match_player::COMMENTARY_ID) as u32 , read_u8(f + match_player::SIDE) as u32 , u32::MAX);
            }
            narrate(call, colour as u32, read_u8(f + match_player::COMMENTARY_ID) as u32 , read_u8(f + match_player::SIDE) as u32 , u32::MAX);
            if sent_off {
                covered!("contest sending off");
                player_left_pitch_with(m, MatchPlayer(f), 0, call);
            }
        }
        if sound != 0x1f7a {
            narrate(call, sound, u32::MAX, side_narrated, u32::MAX);
        }
        if special(lance) {
            covered!("contest special play punished");
            return 0;
        }
        // in mode 1 the extra commentaries look at who conceded (”side 0”) and mark his +0x16
        let (target, lado_extra) = if modo == 1 { (v, zero(MatchPlayer(v))) } else { (f, (read_u8(f + match_player::SIDE) as u32)) };
        if random(9) == 0 {
            narrate(call, event::HARSH_DECISION, u32::MAX, lado_extra, u32::MAX);
            if random(3) == 0 {
                narrate(call, event::REFEREES_A_WANKER, u32::MAX, lado_extra, u32::MAX);
            }
            if sent_off || sound == 0x1f7a {
                write_u8(target + match_player::SENT_OFF, 1);
                if random(7) == 0 {
                    narrate(call, event::TEAM_ARGUES_WITH_REFEREE, u32::MAX, lado_extra, u32::MAX);
                }
            }
        }
        let side = read_i8(f + match_player::SIDE);
        for i in 0..20 {
            let p = m.player(side, i).addr();
            if read_usize(p + match_player::STAFF) == 0 {
                continue;
            }
            let factor = if p == f {
                weight
            } else if read_i8(p + match_player::POSITION) < 0 {
                (weight as f64 * 0.16666666666666666 + 0.83) as f32
            } else {
                ((weight as f64 + 1.0) * 0.5) as f32
            };
            exe::match_player_scale_anger(p, factor);
        }
        call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, f, [0; 5]);
        return 0;
    }
    // a disputa limpa
    if lance_w == 1 {
        covered!("contest defence");
        let strength = if l == 0 { nota_w + 0x11 } else { nota_w - nota_l };
        let r = save_shot_injected(MatchPlayer(wv), strength as i16, &mut |rotina, this, a| {
            if rotina == 0x6d6f70 {
                // the defense narrates with the fifth field whole and the sixth -1
                call(rotina, this, [a[0], a[1], a[2], a[3], (a[4] & 0xff) | 0xff00])
            } else {
                call(rotina, this, a)
            }
        });
        if r == 0 {
            return 0;
        }
    } else if l != 0 {
        let r = random(6);
        let code = if ((r as f64 + read_f32(wv + match_player::JUMPING) as f64) + 3.0) < read_f32(l + match_player::JUMPING) as f64 {
            0x2164
        } else if exe::match_player_get_position(l) == 1 && random(5) != 0 {
            0x214f
        } else {
            0x1f5d
        };
        covered!(match code { 0x2164 => "contest leitura 2164", 0x214f => "contest leitura 214f", _ => "contest leitura 1f5d" });
        narrate(call, code, read_u8(wv + match_player::COMMENTARY_ID) as u32 , read_u8(wv + match_player::SIDE) as u32 , (read_u8(l + match_player::COMMENTARY_ID) as u32) | (read_u8(l + match_player::SIDE) as u32) << 8);
        write_u8(wv + 7, read_u8(wv + 7).wrapping_add(1));
        write_u8(wv + 8, read_u8(wv + 8).wrapping_add(1));
        write_i16(wv + match_player::MATCH_RATING, read_i16(wv + match_player::MATCH_RATING).wrapping_add(0x28));
        write_u8(l + 7, read_u8(l + 7).wrapping_add(1));
        write_i16(l + match_player::MATCH_RATING, read_i16(l + match_player::MATCH_RATING).wrapping_add(if exe::match_player_get_position(l) == 1 { -600 } else { -10 }));
        if exe::match_player_is_last_defender(wv) != 0 {
            write_u8(wv + 9, read_u8(wv + 9).wrapping_add(1));
            write_i16(wv + match_player::MATCH_RATING, read_i16(wv + match_player::MATCH_RATING).wrapping_add(300));
        }
    }
    write_i16(wv + match_player::ACTION, lance_w as i16);
    let k = random(200);
    let far = read_i8(wv + match_player::MOMENT_AGILITY) as i32 * read_i8(wv + match_player::MOMENT_ANTICIPATION) as i32 > k
        || (exe::match_player_distance_to_opponent_goal(wv) as f64) < 2.0
        || exe::cm3_match_engine_is_path_ahead_clear(m, wv, 0) != 0;
    if !far {
        covered!("contest points to the marked play");
        exe::match_player_set_facing_direction(wv, x, y, m.transit_origin_x(), m.transit_origin_y());
    } else if read_i8(wv + match_player::SIDE) == 0 {
        exe::match_player_set_facing_direction(wv, x, y, 4, if y < 9 { y + 3 } else { 11 });
    } else {
        exe::match_player_set_facing_direction(wv, x, y, 4, if y > 3 { y - 3 } else { 0 });
    }
    call(FN_MATCH_PLAYER_TAKE_POSSESSION, wv, [0; 5]);
    write_i16(wv + match_player::BALL_CONTROL, (nota_w - nota_l - 225) as i16);
    write_i16(wv + match_player::BALL_CONTROL, read_i16(wv + match_player::BALL_CONTROL).clamp(-200, 200));
    if l != 0 {
        exe::match_player_add_action_delay(l, b_w);
    }
    call(FN_MATCH_PLAYER_TAKE_TURN, wv, [0; 5]);
    let _ = (a0, a1);
    wv
}

/// Match engine: the contest for the ball at cell (x, y): picks the challengers from both sides, judges tackle and foul
/// through the referee, narrates and applies the outcome; returns the winner [inference]. Wrapper of
/// `tackle_contest_with` with the real outside calls.
pub(crate) unsafe extern "thiscall" fn contest(m: usize, x: u32, y: u32) -> usize {
    tackle_contest_with(Engine(m), x as i8, y as i8, &mut |rotina, this, a| dispatch_tackle_calls(rotina, this, a))
}

/// As bolas paradas que a `restart_play` despacha por `engine::RESTART_TYPE` (2 lateral, 3 escanteio, 4 saida, 5
/// penalti, 6/7 falta, 8 pontape inicial). Na comparacao do reinicio elas sao unidades da fita
/// (`RECORD_RESTART`): por dentro reposicionam jogadores (`player_move`), que a fita grava.
pub(crate) const SET_PIECES: [usize; 6] = [0x6c4290, 0x6c4470, 0x6c4ec0, 0x6c50d0, 0x6c4820, 0x6c51e0];
pub(crate) static RECORD_RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True inside the restart comparison with the tape open (set pieces are recorded as one unit).
pub(crate) fn is_recording_restart() -> bool {
    RECORD_RESTART.load(std::sync::atomic::Ordering::Relaxed) && is_recording()
}

/// `0x6c54a0` (thiscall, `match_eng.cpp`) with the calls that touch things outside injected (`0x6d6f70` narrates,
/// `0x6e1090` substitutes, the set pieces): the restart of play.
///
/// It zeroes the move state (`+0x1c5`, `+0x4782`.., `+0x8ea9`/`+0x8eaa`, `+0xf576`.., the pending move at `+0x475a`..)
/// and, without `+0x1a8`:
///
/// - the 15 minutes since each side's last change (`+0x1d2`/`+0x1d4`; with `+0x8eb2` = 8, both and −1000 in
/// `+0x476a`/`+0x476e`);
///
/// - after 60 minutes, 1 in 6, the first player out of stamina (`+0x4d` < 6750, `+0x10d` zeroed) is narrated (0x21cf);
///
/// - each side's mentality (`0x6df460` at `+0x9032` + 0xd0 × side): if it changed (or at the start) it is saved in
/// `+0x1ab`, with the previous one;
///
/// - mentality 3/4 of the side with the ball (`+0x8eae`): random draw(10) of added time into `+0x8ed0` and half into
/// `+0x8eb7`; the other side, in mentality 1, tires (`0x716450` with 1 + n/9);
///
/// - each side's AI substitution (`0x6e1090`; without a human, or a human with `+0x904b` outside a national team and
/// without `0x5fd480`): minute > random draw(50) + 10 and 55 minutes of play since the last one, then `0x6bbb60` and
/// `0x6bbf60`;
///
/// - near the end of each half (`+0x8ed4` = 495 or 990) the narration 0x21c1 with the added time;
///
/// - the tactics of each side (without a human) that changed mentality, by the marks `0x5b50d0` in the object at
/// `+0x91e2` + 0x18e3 × side, according to the mentality (1 to 5), `+0xe`/`+0x13` of the manager (`+0x9051`), the
/// formation (`+0x905d`: 3-4-3 and 3-5-2 Attacking are already attacking) and `+0x476a`; the narrations 0x2135 to
/// 0x213d (`0x6ce310` decides 0x213b/0x213d), `0x6d10a0` and the cells' mark 0x400000 (`0x5b5290`);
///
/// - with `+0x8ebb` (narrated match), outside corners and penalties, and for free kicks only near goal (table
/// `0xa15e44` >= 5): the crowd chants by score (`0x6ce310`), by the fixed clubs ([`0x9d0230`]..), by nation (`+0x76`:
/// 4/12, 13, 14) or the "Ruud Gullit" one (`0x84b8b0`);
///
/// - and the set piece by `+0x8eb2`.
pub(crate) unsafe fn restart_play_with(m: Engine, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let b = |o: usize| (m.addr() + o) as *mut u8;
    let w = |o: usize| (m.addr() + o) as *mut i16;
    let d = |o: usize| (m.addr() + o) as *mut u32;
    let g = |a: usize| *(a as *const usize);
    let read = |a: usize| core::ptr::read_unaligned(a as *const i32);
    let narr = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32, a7: i8| {
        call(FN_MATCH_EVENTS_ADD_EVENT, m.commentator(), [code | (a7 as u8 as u32) << 16, m.addr() as u32, a3, a4, a5]);
    };
    let player = |side: usize, k: usize| m.player(side as i8, k).addr();
    // the state of the play
    *b(engine::BALL_TRANSIT_TICKS) = 0;
    *d(engine::MOMENTUM_A) = 0;
    *d(engine::MOMENTUM_B) = 0;
    *d(engine::BALL_RECEIVER) = 0;
    *b(engine::BALL_ROLL) = 0;
    *b(engine::BALL_HEIGHT) = 0;
    *d(engine::PASS_RECEIVER) = 0;
    *d(engine::ASSIST_CANDIDATE) = 0;
    *d(engine::PASSER) = 0;
    let mut changed = [false; 2];
    let mut old = [0u8; 2];
    *d(engine::SET_PIECE_TAKER) = 0;
    *w(engine::PASS_POWER) = 0;
    *d(engine::ACTION_FIRST_PLAYER) = 0;
    *b(engine::SHOT_REBOUND) = 0;
    *d(engine::PENDING_PLAY_OFFENDER) = 0;
    *d(engine::PENDING_PLAY_VICTIM) = 0;
    *b(engine::PENDING_PLAY_SERIOUS) = 0;
    *b(engine::PENDING_PLAY_KIND) = 0;
    *b(engine::PASS_TARGET_Y) = 0xff;
    *b(engine::PASS_TARGET_X) = 0xff;
    *w(engine::PENDING_PLAY_CODE) = -1;
    *b(engine::PENDING_PLAY_X) = 0xff;
    *b(engine::PENDING_PLAY_Y) = 0xff;
    *b(engine::PENDING_PLAY_REASON) = 0xff;
    *b(engine::PENDING_PLAY_SEVERITY) = 0xff;
    if *b(engine::GOLDEN_GOAL_SCORED) != 0 {
        return;
    }
    let quinze: [bool; 2] = if *b(engine::RESTART_TYPE) == 8 {
        *d(engine::STANCE_FACTOR) = 0xc47a0000;
        *d(engine::STANCE_FACTOR + 4) = 0xc47a0000;
        [true, true]
    } else {
        let t = *w(engine::CLOCK) as i32;
        [t - *w(engine::LAST_STANCE_CALL_TICK) as i32 > 0xa5, t - *w(engine::LAST_STANCE_CALL_TICK + 2) as i32 > 0xa5]
    };
    let minute = (*w(engine::CLOCK) as i32 / 11) as i8;
    // the first player out of stamina
    if minute > 0x3c && random(6) == 0 {
        covered!("restart out of breath");
        'found: for side in 0..2 {
            for k in 0..20 {
                let j = player(side, k);
                if read_i8(j + match_player::POSITION) >= 0 && read_f32(j + match_player::STAMINA) < 6750.0 && read_i8(j + match_player::MOMENT_WORK_RATE) == 0 {
                    let l = exe::match_player_get_side(j) as u32;
                    narr(call, event::PLAYER_KNACKERED, *((j + match_player::COMMENTARY_ID) as *const u8) as u32, l, u32::MAX, 0);
                    break 'found;
                }
            }
        }
    }
    // each side’s mentality
    for side in 0..2usize {
        if *b(engine::RESTART_TYPE) == 5 || *b(engine::GOLDEN_GOAL_SCORED) != 0 {
            break;
        }
        let new = exe::match_man_choose_mentality(m.addr() + engine::MATCH_MANAGERS + side * 0xd0);
        let old_value = *b(0x1ab + side);
        if new != old_value || *w(engine::CLOCK) <= 1 {
            changed[side] = true;
            old[side] = old_value;
            *b(0x1ab + side) = new;
        }
    }
    // the stoppage time (stance 3/4 of the side with the ball) and the other side’s fatigue
    if *b(engine::POSSESSION_SIDE) != 0xff {
        let mode = *b((0x1ab + *(b(engine::POSSESSION_SIDE) as *const i8) as isize) as usize);
        if mode == 3 || mode == 4 {
            covered!("restart stoppage time");
            let r = random(10) as i8 as i32;
            *w(engine::CLOCK) = (*w(engine::CLOCK)).wrapping_add(r as i16);
            let r2 = random(r / 2);
            *b(engine::STOPPAGE_TIME) = (*b(engine::STOPPAGE_TIME)).wrapping_add(r2 as u8);
            let other = (*b(engine::POSSESSION_SIDE) == 0) as usize;
            if *b(0x1ab + other) == 1 {
                for k in 0..20 {
                    let j = player(other, k);
                    if read_usize(j + match_player::STAFF) != 0 {
                        exe::match_player_scale_anger(j, (r as f64 * read_f64(rdata::F64_0_1111111111) + 1.0) as f32);
                    }
                }
            }
        }
    }
    // the real human on the side (or the AI): +0x904d + 0xd0 x side
    let human_of_truth = |side: usize| -> bool {
        let p = Staff(g(m.addr() + engine::SIDE0_MANAGER + side * 0xd0));
        !p.is_null()
            && read(p.addr()) >= read(G_STAFF_COUNT) - 0x10
            && read(p.addr()) < read(G_STAFF_COUNT)
            && p.classification() != 0
            && (exe::human_manager_is_on_holiday(g(G_HUMAN_MANAGER), p) as i32) == 0
    };
    let club_of = |side: usize| g(m.r#match() + if side == 0 { 0x1c } else { 0x20 });
    // the AI substitution, side 0 and side 1
    for side in 0..2usize {
        let ia = if human_of_truth(side) {
            *b(0x904b + side * 0xd0) != 0 && (exe::database_is_national_team(club_of(side)) as i32) == 0 && (exe::human_manager_controls_reserve_team(g(G_HUMAN_MANAGER), g(m.addr() + engine::SIDE0_MANAGER + side * 0xd0)) as i32) == 0
        } else {
            true
        };
        let last = 0x8ecc + 2 * side;
        if ia && (minute as i32) > random(0x32) + 10 && *w(engine::CLOCK) as i32 - *w(last) as i32 > 0x37 {
            covered!("restart AI substitution");
            call(FN_MATCH_MAN_MAKE_SUBSTITUTIONS, m.addr() + engine::MATCH_MANAGERS + side * 0xd0, [0; 5]);
            *w(last) = *w(engine::CLOCK);
            exe::cm3_match_engine_recalc_side_score(m, side as i8);
            exe::cm3_match_engine_assign_marking_targets(m);
        }
        if side == 0 {
            // near the end of each half, the narrated stoppage time
            let end = match *w(engine::PERIOD_END) {
                0x1ef if minute > 0x27 && minute < 0x2e => Some(0x8d48),
                0x3de if minute > 0x54 && minute < 0x5b => Some(0x8d49),
                _ => None,
            };
            if let Some(f) = end {
                if *b(f) == 0 {
                    covered!("restart stoppage time narrated");
                    let q = *(b(engine::STOPPAGE_TIME) as *const i8) as i32 / 11;
                    let v = if q <= 2 { 2 } else { q as i8 };
                    narr(call, event::TIME_ADDED_ON, *b(engine::POSSESSION_SIDE) as u32, 0, 0, v);
                    *b(f) = 1;
                }
            }
        }
    }
    // the AI tactic by stance
    for side in 0..2usize {
        let blk = Engine(m.addr() + side * 0xd0);
        if human_of_truth(side) {
            if (blk.side0_manager_tactic_slot() as u8) == 0 || (exe::database_is_national_team(club_of(side)) as i32) != 0 || (exe::human_manager_controls_reserve_team(g(G_HUMAN_MANAGER), blk.side0_manager()) as i32) != 0 {
                continue;
            }
        }
        if !changed[side] {
            continue;
        }
        let formation = {
            let n = blk.side0_manager_tactics() as usize;
            let n = if n == 0 { 0xa15934 } else { n };
            std::ffi::CStr::from_ptr(n as *const core::ffi::c_char).to_bytes()
        };
        let attack = formation != b"3-4-3" && formation != b"3-5-2 Attacking";
        let tobj = m.addr() + engine::TACTICS + side * formation_fields::SIZE;
        let manager = blk.side0_manager_sheet() as usize;
        let tb = |o: usize| *((manager + o) as *const i8);
        let lim = |base: i32| if *(b(0x1ad + side) as *const i8) <= 0 { base } else { base + 3 };
        let la = side as u32;
        let casas = || {
            for k in 0..20 {
                let c = read_i8(player(side, k) + match_player::POSITION);
                if c >= 0 {
                    exe::formation_set_player_instruction(tobj, c, 0x400000);
                }
            }
        };
        let quinze_l = quinze[side];
        match *b(0x1ab + side) {
            1 => {
                covered!("restart stance 1");
                let f = if (manager != 0 && read_f32(m.addr() + (0x476a + 4 * side)) < 2.5 && tb(non_player::ATTACKING) <= 6) || !attack { 0x20000 } else { 0x10000 };
                exe::formation_set_team_instruction(tobj, f);
                exe::formation_set_team_instruction(tobj, 0x800);
                exe::formation_set_team_instruction(tobj, 0x2000);
                if *w(engine::CLOCK) <= 1 {
                    narr(call, event::START_GAME_ATTACKING, u32::MAX, la, u32::MAX, 0);
                } else if quinze_l {
                    narr(call, event::GONE_ATTACKING_STYLE_NOW, u32::MAX, la, u32::MAX, 0);
                    *w(0x1d2 + 2 * side) = *w(engine::CLOCK);
                }
                exe::cm3_match_engine_set_instruction_for_top_rated_players(m, side as i8);
            }
            2 => {
                covered!("restart stance 2");
                if manager == 0 || (!(tb(non_player::ATTACKING) as i32 > lim(0xf) && attack) && (tb(non_player::ATTACKING) > 5 || *b(0x1ad + side) == 0 || read_f32(m.addr() + (0x476a + 4 * side)) as f64 > 1.0)) {
                    exe::formation_set_team_instruction(tobj, 0x20000);
                    exe::formation_set_team_instruction(tobj, 0x800);
                } else if tb(non_player::ATTACKING) as i32 > lim(0xf) && attack {
                    exe::formation_set_team_instruction(tobj, 0x10000);
                    exe::formation_set_team_instruction(tobj, 0x800);
                } else {
                    // NaN at +0x476a falls here, like the original’s fcomp
                    exe::formation_set_team_instruction(tobj, 0x8000);
                    exe::formation_set_team_instruction(tobj, if (tb(non_player::DIRECTNESS) as i32) < lim(4) { 0x1000 } else { 0x800 });
                }
                exe::formation_set_team_instruction(tobj, 0x2000);
                if *w(engine::CLOCK) > 1 {
                    if matches!(old[side], 3..=5) {
                        narr(call, event::GONE_NORMAL_STYLE_FROM_DEFENSIVE, u32::MAX, la, u32::MAX, 0);
                    } else if old[side] == 1 && quinze_l {
                        narr(call, event::GONE_NORMAL_STYLE_FROM_ATTACKING, u32::MAX, la, u32::MAX, 0);
                        *w(0x1d2 + 2 * side) = *w(engine::CLOCK);
                    }
                }
                casas();
            }
            mode @ (3 | 4) => {
                if mode == 3 {
                    covered!("restart stance 3");
                    if manager != 0 {
                        exe::formation_set_team_instruction(tobj, if tb(non_player::ATTACKING) > 0x10 { 0x20000 } else { 0x8000 });
                        exe::formation_set_team_instruction(tobj, if (tb(non_player::DIRECTNESS) as i32) < lim(10) { 0x1000 } else { 0x800 });
                    } else {
                        exe::formation_set_team_instruction(tobj, 0x8000);
                        exe::formation_set_team_instruction(tobj, 0x1000);
                    }
                    exe::formation_set_team_instruction(tobj, 0x2000);
                } else {
                    covered!("restart stance 4");
                    exe::formation_set_team_instruction(tobj, if manager != 0 && tb(non_player::ATTACKING) > 0x12 { 0x20000 } else { 0x8000 });
                    exe::formation_set_team_instruction(tobj, 0x800);
                    exe::formation_set_team_instruction(tobj, 0x4000);
                }
                if *w(engine::CLOCK) <= 1 {
                    narr(call, if mode == 3 { event::START_GAME_DEFENSIVE } else { event::START_GAME_ULTRA_DEFENSIVE }, u32::MAX, la, u32::MAX, 0);
                } else if (old[side] == 2 || old[side] == 1) && quinze_l {
                    let (mut c1, mut c2, mut c3, mut c4, mut c5) = (0i8, 0i8, 0u8, 0u8, 0u8);
                    let r = exe::cm3_match_engine_get_goal_margin(m, side as i8, &mut c1, &mut c2, &mut c3, &mut c4, &mut c5, 0) as u8;
                    narr(call, if (r as i8) > 0 { event::GONE_DEFENSIVE_STYLE_FROM_ATTACKING } else { event::GONE_DEFENSIVE_STYLE_FROM_ATTACKING_BUT_NOT_WINNING }, u32::MAX, la, u32::MAX, 0);
                    *w(0x1d2 + 2 * side) = *w(engine::CLOCK);
                }
                casas();
            }
            5 => {
                covered!("restart stance 5");
                if manager != 0 {
                    let e = tb(non_player::ATTACKING);
                    exe::formation_set_team_instruction(tobj, if e > 0x10 && attack { 0x10000 } else if e > 0xc { 0x20000 } else { 0x8000 });
                    exe::formation_set_team_instruction(tobj, if (tb(non_player::DIRECTNESS) as i32) < lim(10) { 0x1000 } else { 0x800 });
                } else {
                    exe::formation_set_team_instruction(tobj, 0x20000);
                    exe::formation_set_team_instruction(tobj, 0x1000);
                }
                exe::formation_set_team_instruction(tobj, 0x2000);
                if quinze_l {
                    narr(call, event::SITTING_BACK, u32::MAX, la, u32::MAX, 0);
                    *w(0x1d2 + 2 * side) = *w(engine::CLOCK);
                }
                casas();
            }
            _ => {}
        }
    }
    // the crowd chants (narrated match)
    'cantos: {
        let mode = *b(engine::RESTART_TYPE);
        if *b(engine::LIVE_MATCH) == 0 || mode == 3 || mode == 5 {
            break 'cantos;
        }
        if mode == 6 {
            // on a foul, only near the goal (chance from table 0xa15e44 >= 5)
            let chance = |x: i32, y: i32| -> f32 {
                let (x, y) = (x as i8, y as i8);
                if (0..=8).contains(&x) && (0..=11).contains(&y) { read_f32(G_CELL_DISTANCE_TABLE + (y as usize * 9 + x as usize) * 4) } else { 1000.0 }
            };
            let x = ((*(b(engine::BALL_X) as *const i8) as i32) - 4).abs();
            let ycol = *(b(engine::BALL_Y) as *const i8) as i32;
            let side = *b(engine::POSSESSION_SIDE);
            if side == 0 && (chance(x, (ycol - 0xb).abs()) as f64) < 5.0 {
                break 'cantos;
            }
            if side == 1 && (chance(x, ycol.abs()) as f64) < 5.0 {
                break 'cantos;
            }
        }
        let (mut o1, mut o2, mut o3, mut o4, mut o5) = (0i8, 0i8, 0u8, 0u8, 0u8);
        (exe::cm3_match_engine_get_goal_margin(m, 0, &mut o1, &mut o2, &mut o3, &mut o4, &mut o5, 0) as u8);
        let (v1, v2, empate) = (o1 as i32, o2 as i32, o3);
        let canto = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, side: u32| {
            covered!("restart goal_crowd_reaction chant");
            narr(call, code, u32::MAX, side, u32::MAX, 0);
        };
        // a club’s corners (`lado_clube` 0 home, 1 away): the other side’s with +0x77 = 8, the fixed ones
        // and those of the nation
        let cantos_de = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, side_club: usize| {
            let other = club_of(1 - side_club);
            if exe::manager_manager_is_club_in_financial_trouble(g(G_MANAGER_MANAGER), other) != 0 && *((g(other + club::NATION) + nation::FIRST_LANGUAGE) as *const u8) == 8 {
                canto(call, event::CHANT_SACK_THE_BOARD, (1 - side_club) as u32);
                return;
            }
            let club = Club(club_of(side_club));
            for (fixo, code) in [(0x9d0230usize, 0x2127u32), (0x9d0234, 0x2128), (0x9d0238, 0x2163), (0x9d0268, 0x2166), (0x9d023c, 0x212b), (0x9d0240, 0x212c), (G_KEY_CLUB_LIVERPOOL, 0x212d)] {
                if random(2) == 0 && read(club.addr()) == read(fixo) {
                    canto(call, code, side_club as u32);
                    return;
                }
            }
            match club.nation().actual_region() as i8  {
                4 | 12 => {
                    let r = random(2);
                    canto(call, if r == 0 { event::CHANT_SOUTH_AMERICA } else { event::CHANT_LATIN }, side_club as u32);
                }
                13 => {
                    let r = random(2);
                    canto(call, if r == 0 { event::CHANT_EUROPEAN } else { event::CHANT_LATIN }, side_club as u32);
                }
                14 => canto(call, event::SILENT_RANDOM_CHANT, side_club as u32),
                _ => {}
            }
        };
        // A: losing (or drawn without qualification) by random draw(10), the “Ruud Gullit”
        if (v1 < v2 || (v1 == v2 && empate == 0)) && random(10) == 0 && exe::staff_name_equals(m.side0_manager(), 0x9b63a8) != 0 {
            canto(call, event::CHANT_SEXY_FOOTBALL_ARSE, 1);
            break 'cantos;
        }
        // B/C: the away club’s supporters
        let r = random(v2 - v1 + 1);
        let away = r != 0 && (v1 < v2 || (v1 == v2 && empate == 0));
        if away || random(v1 - v2 + 5) == 0 {
            cantos_de(call, 1);
            break 'cantos;
        }
        // E/F: the home crowd
        let r = random(v1 - v2 + 1);
        let home = r != 0 && (v1 > v2 || (v1 == v2 && empate != 0));
        if home || random(v2 - v1 + 5) == 0 {
            cantos_de(call, 0);
        }
    }
    // the set piece
    match *b(engine::RESTART_TYPE) {
        1 => {}
        2..=8 => {
            let k = match *b(engine::RESTART_TYPE) {
                2 => 0,
                3 => 1,
                4 => 2,
                5 => 3,
                6 | 7 => 4,
                _ => 5,
            };
            call(SET_PIECES[k], m.addr(), [0; 5]);
        }
        _ => {
            // simplification: the original shows the ”Error” box (match_eng.cpp, line 0x29ab) and exits the game
            *(G_MOUSE_LEFT_BUTTON_DOWN as *mut u32) = 0;
        }
    }
}

/// Rust-mode dispatch of the restart's recorded calls: set pieces go to the game address, the rest as in the tackle
/// dispatch.
pub(crate) unsafe fn dispatch_restart_call(routine: usize, this: usize, a: [u32; 5]) -> u32 {
    if SET_PIECES.contains(&routine) {
        let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(routine);
        f(this);
        return 0;
    }
    dispatch_tackle_calls(routine, this, a)
}

/// resets the play state (`engine::BALL_TRANSIT_TICKS`, `engine::MOMENTUM_A`.., `engine::BALL_HEIGHT`/`engine::BALL_ROLL`, `engine::PASSER`.., the pending play `engine::PENDING_PLAY_KIND`..) and, without
/// +0x1a8: the 15 minutes since each side's last change (`engine::LAST_STANCE_CALL_TICK`/+0x1d4); after 60 minutes, 1 in 6, the first player out
/// of breath (+0x4d < 6750) narrated (0x21cf); each side's posture (`stance`) stored in +0x1ab with the previous one;
/// with posture 3/4 for the side with the ball, draw(10) of stoppage time (`engine::CLOCK`, half in `engine::STOPPAGE_TIME`) and the other side
/// tiring in posture 1 (`exe::match_player_scale_anger`); the AI substitution (`exe::match_man_make_substitutions` on `engine::MATCH_MANAGERS` + 0xd0 × side; no human, or an automatic
/// human) with minute > draw(50) + 10 and 55 of play since the last, `exe::cm3_match_engine_recalc_side_score` and `individual_marking`; the narrated stoppage time
/// (0x21c1) near the end of each half; the AI tactics by posture (`set_formation_flag` marks on object `engine::TACTICS` + 0x18e3 × side, by
/// the manager's +0xe/+0x13, the formation `engine::SIDE0_MANAGER_TACTICS` and `engine::STANCE_FACTOR`; narrations 0x2135 to 0x213d, `exe::cm3_match_engine_set_instruction_for_top_rated_players`, the squares'
/// 0x400000 mark); with `engine::LIVE_MATCH` the crowd chants (score `exe::cm3_match_engine_get_goal_margin`, fixed clubs [0x9d0230].., nation +0x76, "Ruud Gullit"
/// `exe::staff_name_equals`); and the set piece by `engine::RESTART_TYPE` (throw-in, corner, kick-off, penalty, free kick, kick-off). Ghidra's
/// pseudocode gets postures 2 and 3 wrong ("previous 3/4/5" and "previous 1/2" become "== true"): ported from the
/// disassembly. Compared through the tape (set pieces are units with `RECORD_RESTART`, since they reposition players
/// through `player_move`)
/// Original: `restart_play` (0x6c54a0, match_eng.cpp (3.2 KB, called by 0x6b98c0), thiscall).
pub(crate) unsafe extern "thiscall" fn restart_play(m: usize) {
    restart_play_with(Engine(m), &mut |r, t, a| dispatch_restart_call(r, t, a))
}

// Loop calls by address: each goes through its own hook (Rust copy or comparer).
/// Calls the thiscall function at address a with `this` and no arguments.
pub(crate) unsafe fn call_thiscall0(a: usize, this: usize) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u32>(a)(this)
}
/// Calls the thiscall function at address a with `this` and 1 argument.
pub(crate) unsafe fn call_thiscall1(a: usize, this: usize, x: u32) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, u32) -> u32>(a)(this, x)
}
/// Calls the thiscall function at address a with `this` and 2 arguments.
pub(crate) unsafe fn call_thiscall2(a: usize, this: usize, x: u32, y: u32) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, u32, u32) -> u32>(a)(this, x, y)
}
/// Calls the thiscall function at address a with `this` and 3 arguments.
pub(crate) unsafe fn call_thiscall3(a: usize, this: usize, x: u32, y: u32, z: u32) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, u32, u32, u32) -> u32>(a)(this, x, y, z)
}
/// Calls the thiscall function at address a with `this` and 4 arguments.
pub(crate) unsafe fn call_thiscall4(a: usize, this: usize, x: u32, y: u32, z: u32, w: u32) -> u32 {
    core::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, u32, u32, u32, u32) -> u32>(a)(this, x, y, z, w)
}

/// End of match from the loop: runs fechamento (post-match reputations) and restores the saved tactics (`store_instructions`) of
/// each human-managed club whose manager lacks the `exe::human_manager_controls_reserve_team` flag.
pub(crate) unsafe fn finish_match_for_clubs(m: usize) {
    let u = |q: usize, o: usize| read_usize(q + o);
    exe::match_eng_update_post_match_reputations(m);
    for (o, marca) in [(0x1c, 0x40), (0x20, 0x41)] {
        let t = u(m, engine::MATCH);
        if read_i8(t + marca) == 0 && exe::human_manager_is_human_club(u(t, o), 1, 1, 0, 0) != 0 && call_thiscall1(FN_HUMAN_MANAGER_CONTROLS_RESERVE_TEAM, u(G_HUMAN_MANAGER, 0), u(u(t, o), 0xcf) as u32) == 0 {
            call_thiscall4(FN_TACTICS_CLEAR_OR_RESTORE_SELECTION, u(G_TACTICS, 0), u(t, o) as u32, 1, 0, 0);
        }
    }
}

/// Stores each side's player nearest the ball (0x6c30e0, engine `engine::NEAREST_TO_BALL`/`engine::NEAREST_TO_BALL_SIDE1`) and whether each side's goalkeeper is
/// nearest (0x6c3010, `engine::GOALKEEPER_NEAREST`/`engine::GOALKEEPER_NEAREST_SIDE1`).
pub(crate) unsafe fn update_nearest_to_ball(m: Engine) {
    let (bx, by) = (m.ball_x(), m.ball_y());
    let a0 = (2..=6).contains(&bx) && (0..=1).contains(&by);
    m.set_nearest_to_ball(call_thiscall4(FN_CM3_MATCH_ENGINE_FIND_NEAREST_OUTFIELD_PLAYER, m.addr(), 0, bx as u8 as u32, by as u8 as u32, !a0 as u32) as usize);
    let (bx, by) = (m.ball_x(), m.ball_y());
    let a1 = (2..=6).contains(&bx) && (10..=11).contains(&by);
    m.set_nearest_to_ball_side1(call_thiscall4(FN_CM3_MATCH_ENGINE_FIND_NEAREST_OUTFIELD_PLAYER, m.addr(), 1, bx as u8 as u32, by as u8 as u32, !a1 as u32) as usize);
    for (side, campo) in [(0u32, 0x8eac), (1, 0x8ead)] {
        let (bx, by) = (m.ball_x(), m.ball_y());
        let g = call_thiscall1(FN_CM3_MATCH_ENGINE_GET_GOALKEEPER, m.addr(), side);
        write_u8(m.addr() + campo, call_thiscall3(FN_CM3_MATCH_ENGINE_IS_CLOSEST_TEAMMATE_TO_CELL, m.addr(), g, bx as u8 as u32, by as u8 as u32) as u8);
    }
}

/// The match engine loop: `n` match instants. Match already decided: quick simulation, standout, closing, humans'
/// instructions restored, referee rating (2). Each instant: punishments, shoot-out, kick-off, drawn substitution,
/// marked incident, restart and taker; on the clock, abandonment (8), period (4) and full time (2 or 4); then
/// possession, each player's time, lines, nearest to the ball, marking and each active player's decision
/// (`decide_player`), with the pending shot and the contest. Validated by the career. Ret 4: the engine loop, `n`
/// instants of the match. Match already decided (+0): quick simulation (`quick_simulation`), standout
/// (`choose_standout`), closing, the humans' instructions restored and the referee rating (`referee_grade`); returns 2.
/// Otherwise clears the player sheets and the pointers of those who left and, at each instant: pending punishments
/// (`FN_CM3_MATCH_ENGINE_PROCESS_QUEUED_FOULS`), penalty shoot-out (`FN_CM3_MATCH_ENGINE_RUN_PENALTY_SHOOTOUT_STEP`; at
/// the end, 2), the narrated kick-off (0x212f/0x1f74), the randomly drawn substitution, the marked incident
/// (`apply_foul`/`clear_move`), the restart (`restart_play`) and the set-piece taker
/// (`exe::cm3_match_engine_pick_restart_taker`). On the clock (`engine::CLOCK`): end by abandonment (8), the period
/// (`period_completed`: 4 at the breaks; end of the match with the aggregate score, `record_tactic_result` and 2 or 4).
/// Ball in play (`roll_ball`) or stopped adds stoppage time; otherwise possession
/// (`FN_CM3_MATCH_ENGINE_RECORD_POSSESSION_TICK`), each player's time (`update_player`), the lines (`defensive_lines`,
/// `store_extremes`, `player_order`), those nearest to the ball, the pressure in the areas
/// (`FN_CM3_MATCH_ENGINE_UPDATE_SIDE_PRESSURE_FLAG`), the marking
/// (`designated_marked`/`FN_CM3_MATCH_ENGINE_CHOOSE_MARKING_TARGET`) and each active player's decision
/// (`decide_player`), with the pending shot (`shot`) and the contest (`FN_CM3_MATCH_ENGINE_RESOLVE_BALL_CHALLENGE`).
/// Returns 1 at the end of the `n` instants.
/// Original: `engine_loop` (0x6b98c0, match_eng.cpp (4.8 KB), thiscall, ret 4).
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe extern "thiscall" fn engine_loop(m: usize, n_in: u32) -> u32 {
    let narrate = |code: u32, a4: u32| {
        let f: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, u32, u32) = core::mem::transmute(FN_MATCH_EVENTS_ADD_EVENT);
        f(read_usize(m + engine::COMMENTATOR), code, m as u32, u32::MAX, a4, u32::MAX, u32::MAX, 0);
    };
    let acrescimos = || {
        let r = random(10) as i8;
        write_i16(m + engine::CLOCK, read_i16(m + engine::CLOCK).wrapping_add(r as i16));
        let v = random(ftol(r as f64 * read_f64(rdata::F64_0_8)));
        write_u8(m + engine::STOPPAGE_TIME, read_u8(m + engine::STOPPAGE_TIME).wrapping_add(v as u8));
    };
    let mut n = n_in as u8 as i8;
    if read_i8(m + 0) != 0 {
        call_thiscall0(FN_CM3_MATCH_ENGINE_QUICK_SIMULATE_MATCH, m);
        call_thiscall0(FN_CM3_MATCH_ENGINE_PICK_MAN_OF_THE_MATCH, m);
        finish_match_for_clubs(m);
        call_thiscall0(FN_CM3_MATCH_ENGINE_RECORD_REFEREE_RATING, m);
        return 2;
    }
    for side in 0..2 {
        for k in 0..20 {
            let f = Engine(m).player(side as i8, k as usize).addr();
            if read_i8(f + match_player::POSITION) >= 0 && *((f + match_player::ENGINE) as *const u32) == 0 {
                write_u8(f + match_player::POSITION, 0xfb);
            }
        }
    }
    for o in [0xf576, 0xf57a, 0xf57e, 0xf5ae, 0x91de, 0xf586, 0xf58a, 0xf5a6, 0xf5aa, 0xf58e, 0xf592] {
        let q = read_usize(m + o);
        if q != 0 && *((q + match_player::ENGINE) as *const usize) == 0 {
            write_usize(m + o, 0);
        }
    }
    'instante: while n != 0 {
        crate::extension::instant(m);
        if left_to_quick_simulation(Engine(m)) {
            return 1; // it decides the rest, on the next call
        }
        if read_i8(m + engine::PUNISHMENT_STATE) == 1 {
            call_thiscall1(FN_CM3_MATCH_ENGINE_PROCESS_QUEUED_FOULS, m, 0);
            n = n.wrapping_sub(1);
            continue;
        }
        match read_i8(m + engine::SHOOTOUT_STATE) {
            1..=3 => {
                call_thiscall1(FN_CM3_MATCH_ENGINE_RUN_PENALTY_SHOOTOUT_STEP, m, 4);
                if read_i8(m + engine::SHOOTOUT_STATE) == 0 {
                    covered!("loop penalties decided");
                    finish_match_for_clubs(m);
                    call_thiscall1(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m, read_i16(m + engine::PERIOD_END) as u16 as u32);
                    call_thiscall0(FN_CM3_MATCH_ENGINE_RECORD_REFEREE_RATING, m);
                    return 2;
                }
                n = n.wrapping_sub(1);
                continue;
            }
            4..=6 => {
                call_thiscall1(FN_CM3_MATCH_ENGINE_RUN_PENALTY_SHOOTOUT_STEP, m, 3);
                if read_i8(m + engine::SHOOTOUT_STATE) == 0 {
                    covered!("loop penalties decided without summary");
                    finish_match_for_clubs(m);
                    call_thiscall0(FN_CM3_MATCH_ENGINE_RECORD_REFEREE_RATING, m);
                    return 2;
                }
                n = n.wrapping_sub(1);
                continue;
            }
            _ => {}
        }
        if read_i8(m + engine::KICKOFF_ANNOUNCED) == 0 && read_i8(m + engine::RESTART_TYPE) == 8 && read_i8(m + engine::GOLDEN_GOAL_SCORED) == 0 {
            narrate(if read_i16(m + engine::CLOCK) > 1 { event::KICK_OFF } else { event::START_MATCH }, read_i8(m + engine::POSSESSION_SIDE) as u8 as u32);
            write_u8(m + engine::KICKOFF_ANNOUNCED, 1);
            continue;
        }
        if read_i8(m + engine::RESTART_TYPE) != 0 && read_i8(m + engine::PUNISHMENT_STATE) == 0 && read_i8(m + engine::GOLDEN_GOAL_SCORED) == 0 {
            // the random substitution: a player on the pitch, up to 20 attempts (0x7164b0 releases those off it)
            let mut attempts = 0i8;
            let sheet = |a: i8, c: i8| Engine(m).player(a, c as usize).addr();
            let (a, c) = loop {
                let a = random(2) as i8;
                let c = random(0x14) as i8;
                attempts += 1;
                if read_i8(sheet(a, c) + match_player::POSITION) >= 0 {
                    break (a, c);
                }
                if attempts >= 0x14 {
                    break (a, c);
                }
                if call_thiscall2(FN_MATCH_PLAYER_PASSES_ANGER_CHECK, sheet(a, c), 1, 0) as u8 != 0 {
                    break (a, c);
                }
            };
            if attempts < 0x14 && read_i8(sheet(a, c) + match_player::POSITION) >= 0 {
                call_thiscall1(FN_CM3_MATCH_ENGINE_PROCESS_QUEUED_FOULS, m, sheet(a, c) as u32);
                if read_i8(m + engine::PUNISHMENT_STATE) != 0 {
                    continue;
                }
            }
        }
        if read_i8(m + engine::PUNISHMENT_STATE) == 2 {
            write_u8(m + engine::PUNISHMENT_STATE, 0);
        }
        // the play called
        let q = read_usize(m + engine::PENDING_PLAY_OFFENDER);
        if read_i8(m + engine::PENDING_PLAY_KIND) != 0 && q != 0 {
            let cl = read_i8(q + match_player::SIDE);
            if read_i8(m + engine::RESTART_TYPE) != 0 {
                let d = read_usize(m + engine::BALL_HOLDER);
                let (by, ly) = (read_i8(m + engine::BALL_Y), read_i8(m + engine::PENDING_PLAY_Y));
                if d != 0 && read_i8(d + match_player::SIDE) as i32 == (cl == 0) as i32 && ((by > ly && cl == 1) || (by < ly && cl == 0)) {
                    covered!("loop move discarded");
                    call_thiscall0(FN_CM3_MATCH_ENGINE_CLEAR_PENDING_FOUL, m);
                } else if random(5) == 0 && call_thiscall0(FN_CM3_MATCH_ENGINE_AWARD_PENDING_FOUL, m) as u8 != 0 {
                    continue;
                }
            } else if random(7) == 0 {
                let v = if read_i8(m + engine::PENDING_PLAY_KIND) != 0 && read_usize(m + engine::PENDING_PLAY_OFFENDER) != 0 { (read_i8(read_usize(m + engine::PENDING_PLAY_OFFENDER) + match_player::SIDE) == 0) as u32 } else { 0xff };
                narrate(event::WHISTLE_GONE_FOR_PREVIOUS_INCIDENT, v);
                if call_thiscall0(FN_CM3_MATCH_ENGINE_AWARD_PENDING_FOUL, m) as u8 != 0 {
                    continue;
                }
            }
        }
        if read_i8(m + engine::GOLDEN_GOAL_SCORED) == 0 {
            if read_i8(m + engine::RESTART_TYPE) != 0 {
                call_thiscall0(FN_CM3_MATCH_ENGINE_HANDLE_STOPPAGE, m);
            }
            let d = read_usize(m + engine::BALL_HOLDER);
            if read_i8(m + engine::GOLDEN_GOAL_SCORED) == 0 && read_i8(m + engine::RESTART_TYPE) != 0 && (d == 0 || read_i8(d + match_player::POSITION) < 0) {
                covered!("loop set piece pick_restart_taker");
                let c = call_thiscall3(FN_CM3_MATCH_ENGINE_PICK_RESTART_TAKER, m, read_i8(m + engine::POSSESSION_SIDE) as u8 as u32, read_i8(m + engine::RESTART_TYPE) as u8 as u32, 0) as usize;
                if c == 0 {
                    leave_to_quick_simulation(Engine(m), read_i8(m + engine::POSSESSION_SIDE));
                    continue;
                }
                write_usize(m + engine::BALL_HOLDER, c);
                call_thiscall2(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL, c, read_i8(m + engine::BALL_X) as u8 as u32, read_i8(m + engine::BALL_Y) as u8 as u32);
                write_i16(read_usize(m + engine::BALL_HOLDER) + match_player::BALL_CONTROL, 200);
                call_thiscall0(FN_MATCH_PLAYER_TAKE_POSSESSION, read_usize(m + engine::BALL_HOLDER));
                let d = if read_i8(m + engine::POSSESSION_SIDE) != 0 { 1 } else { 0xa };
                call_thiscall4(FN_MATCH_PLAYER_SET_FACING_DIRECTION, read_usize(m + engine::BALL_HOLDER), read_i8(m + engine::BALL_X) as u8 as u32, read_i8(m + engine::BALL_Y) as u8 as u32, 4, d);
            }
        }
        if left_to_quick_simulation(Engine(m)) {
            return 1; // the last player of a side went off at the stoppage: what follows reads its goalkeeper
        }
        write_i16(m + engine::SUB_TICK, read_i16(m + engine::SUB_TICK).wrapping_add(1));
        if read_i16(m + engine::SUB_TICK) >= 1 || read_i8(m + engine::GOLDEN_GOAL_SCORED) != 0 {
            n = n.wrapping_sub(1);
            let limit = read_i8(m + engine::ABANDON_MINUTE);
            if limit != -1 && (limit as i16).wrapping_mul(11) < read_i16(m + engine::CLOCK) {
                covered!("loop abandonment");
                write_u8(m + engine::SCORE, 0xfd);
                write_u8(m + engine::SCORE_SIDE1, 0xfd);
                write_u8(read_usize(m + engine::MATCH) + fixture::HOME_GOALS, 0xfd);
                write_u8(m + engine::RESTART_TYPE, 0);
                narrate(event::MATCH_ABANDONED_PITCH_CONDITION, 0);
                return 8;
            }
            if read_i8(m + engine::LIVE_MATCH) != 0 {
                call_thiscall1(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m, 0x3de);
            }
            write_i16(m + engine::CLOCK, read_i16(m + engine::CLOCK).wrapping_add(1));
            write_i16(m + engine::SUB_TICK, 0);
            match call_thiscall0(FN_CM3_MATCH_ENGINE_PERIOD_COMPLETED, m) as i8 {
                0 => {
                    for side in [0i8, 1] {
                        for k in 0..20 {
                            let f = Engine(m).player(side, k).addr();
                            if read_i8(f + match_player::POSITION) >= 0 {
                                call_thiscall0(FN_MATCH_PLAYER_UPDATE_RATINGS_AND_CONDITION, f);
                            }
                        }
                    }
                }
                1..=3 => return 4,
                4 => {
                    // end of the match
                    call_thiscall0(FN_CM3_MATCH_ENGINE_PICK_MAN_OF_THE_MATCH, m);
                    let t = Fixture(read_usize(m + engine::MATCH));
                    let tb = |o: usize| (t.addr() + o) as *mut u8;
                    let ag = t.home_aggregate();
                    if ag != -1 {
                        if t.home_goals_extra_time() != -1 {
                            *tb(fixture::HOME_AGGREGATE) = (*tb(fixture::HOME_GOALS_EXTRA_TIME)).wrapping_add(ag as u8);
                            *tb(fixture::AWAY_AGGREGATE) = (*tb(fixture::AWAY_AGGREGATE)).wrapping_add(*tb(fixture::AWAY_GOALS_EXTRA_TIME));
                        } else {
                            *tb(fixture::HOME_AGGREGATE) = (*tb(fixture::HOME_GOALS)).wrapping_add(ag as u8);
                            *tb(fixture::AWAY_AGGREGATE) = (*tb(fixture::AWAY_AGGREGATE)).wrapping_add(*tb(fixture::AWAY_GOALS));
                        }
                    }
                    if read_i32(t.addr()) != -2 {
                        call_thiscall1(FN_TACTICS_RECORD_TACTIC_RESULT, read_usize(G_TACTICS), t.addr() as u32);
                    }
                    let p = read_i8(m + engine::SHOOTOUT_STATE);
                    if p != 0 {
                        covered!("loop end for penalties");
                        write_i16(m + engine::CLOCK, (read_i16(m + engine::CLOCK) as i32 / 30 * 30) as i16);
                        narrate(if p == 1 { event::ANNOUNCE_SHOOTOUT } else { event::ANNOUNCE_PENALTIES }, 0);
                        return 4;
                    }
                    finish_match_for_clubs(m);
                    call_thiscall0(FN_CM3_MATCH_ENGINE_RECORD_REFEREE_RATING, m);
                    return 2;
                }
                r => {
                    // simplification: the original stops the game with ”Error” (match_eng.cpp, line 0x776); 0x6bd930 only returns 0..=4
                    linha(&format!("engine: engine_loop: the period returned {}", r));
                    std::process::abort();
                }
            }
        }
        // ball in play or dead: only stoppage time
        if read_i8(m + engine::RESTART_TYPE) == 0 && {
            call_thiscall0(FN_CM3_MATCH_ENGINE_MOVE_LOOSE_BALL, m);
            read_i8(m + engine::RESTART_TYPE) != 0
        } {
            acrescimos();
            continue;
        }
        if read_usize(m + engine::PASS_RECEIVER) != read_usize(m + engine::BALL_HOLDER) && read_usize(m + engine::BALL_HOLDER) != 0 {
            write_usize(m + engine::PASS_RECEIVER, 0);
            write_usize(m + engine::ASSIST_CANDIDATE, 0);
        }
        call_thiscall2(FN_CM3_MATCH_ENGINE_RECORD_POSSESSION_TICK, m, read_i8(m + engine::POSSESSION_SIDE) as u8 as u32, read_i8(m + engine::LIVE_MATCH) as u8 as u32);
        for side in [0i8, 1] {
            for k in 0..20 {
                let f = Engine(m).player(side, k).addr();
                if read_i8(f + match_player::POSITION) >= 0 {
                    call_thiscall0(FN_MATCH_PLAYER_UPDATE_MATCH_RATING, f);
                }
            }
        }
        call_thiscall0(FN_CM3_MATCH_ENGINE_UPDATE_OFFSIDE_LINES, m);
        call_thiscall0(FN_CM3_MATCH_ENGINE_UPDATE_DEFENSIVE_LINES, m);
        call_thiscall0(FN_CM3_MATCH_ENGINE_BUILD_ACTION_ORDER, m);
        write_usize(m + engine::ACTION_FIRST_PLAYER, 0);
        update_nearest_to_ball(Engine(m));
        write_u8(m + 2, 0xff);
        write_u8(m + 3, 0xff);
        let (mut vx, mut vy) = (read_i8(m + engine::BALL_X), read_i8(m + engine::BALL_Y));
        if read_u32(m + engine::TACTICS_FLAGS) & 0x1000 != 0 {
            call_thiscall1(FN_CM3_MATCH_ENGINE_UPDATE_SIDE_PRESSURE_FLAG, m, 0);
        }
        if read_u32(m + engine::TACTICS_FLAGS_SIDE1) & 0x1000 != 0 {
            call_thiscall1(FN_CM3_MATCH_ENGINE_UPDATE_SIDE_PRESSURE_FLAG, m, 1);
        }
        let list = |i: i32| read_usize(m + engine::ACTIVE_LIST + i as usize * 4);
        let mut i = 0i8;
        while i < read_i8(m + engine::ACTIVE_LIST_COUNT) {
            let q = list(i as i32);
            write_i8(q + match_player::ACTION_ORDER, i);
            write_u8(q + match_player::MARKER_COUNT, 0);
            write_usize(q + match_player::MARKING_TARGET, 0);
            i += 1;
        }
        // the markings
        let mut i = 0i8;
        while i < read_i8(m + engine::ACTIVE_LIST_COUNT) {
            let q = list(i as i32);
            i += 1;
            let side = read_i8(q + match_player::SIDE);
            if call_thiscall1(FN_FORMATION_GET_MARKING_TYPE, m + engine::TACTICS + side as isize as usize * formation_fields::SIZE, read_i8(q + match_player::POSITION) as u8 as u32) & 1 != 0 {
                continue;
            }
            let mut target = call_thiscall0(FN_MATCH_PLAYER_FIND_MAN_MARKING_TARGET, q) as usize;
            if target == 0 {
                if call_thiscall0(FN_MATCH_PLAYER_GET_POSITION, q) as u16 == 1 || q == read_usize(m + engine::BALL_HOLDER) {
                    continue;
                }
                let table = || call_thiscall0(FN_MATCH_PLAYER_GET_POSITION, q);
                let by = read_i8(m + engine::BALL_Y);
                let mark = if read_u32(m + engine::TACTICS_FLAGS + side as isize as usize * formation_fields::SIZE) & 0x4000 != 0 {
                    true
                } else if read_i8(m + engine::POSSESSION_SIDE) == side && if side == 0 { by >= 3 } else { by <= 8 } {
                    false
                } else if (table() & 4 != 0 || table() & 2 != 0) && call_thiscall0(FN_MATCH_PLAYER_IS_BALL_IN_OWN_HALF, q) as u8 != 0 {
                    true
                } else {
                    let bottom = if table() & 8 == 0 && table() & 0x10 == 0 {
                        false
                    } else if side == 0 {
                        by < 3
                    } else {
                        by > 8
                    };
                    bottom || is_in_attacked_box((side != 1) as i8, read_i8(m + engine::BALL_X), by)
                };
                if !mark {
                    continue;
                }
                target = call_thiscall1(FN_CM3_MATCH_ENGINE_CHOOSE_MARKING_TARGET, m, q as u32) as usize;
                if target == 0 {
                    continue;
                }
            }
            write_usize(q + match_player::MARKING_TARGET, target);
            let k = read_i8(target + match_player::MARKER_COUNT);
            if k < 3 {
                write_usize(target + match_player::MARKERS + k as usize * 4, q);
                write_u8(target + match_player::MARKER_COUNT, (k + 1) as u8);
            }
        }
        // the decision of each active player
        let mut cansou = false;
        let mut i = 0i32;
        while i < read_i8(m + engine::ACTIVE_LIST_COUNT) as i32 {
            let q = list(i);
            if read_usize(q + match_player::MARKING_TARGET) == 0 || read_i8(m + engine::POSSESSION_SIDE) == read_i8(q + match_player::SIDE) {
                if !cansou || read_i8(q + match_player::MOMENT_PACE) as i32 > random(10) {
                    call_thiscall0(FN_MATCH_PLAYER_TAKE_TURN, q);
                }
                let q = list(i);
                let action = read_i16(q + match_player::ACTION);
                if action == 0x11 || action == 0x12 {
                    let v = read_f32(q + if action == 0x11 { 0x71 } else { 0xc1 }) as f64;
                    if random(ftol(read_f32(rdata::F32_2010) as f64 - v * read_f32(rdata::F32_100) as f64)) == 0 {
                        cansou = true;
                    }
                }
                if read_i8(m + engine::RESTART_TYPE) != 0 || read_i8(m + engine::GOLDEN_GOAL_SCORED) != 0 {
                    acrescimos();
                    if read_i8(m + engine::SUBSTITUTION_PENDING) != 0 {
                        call_thiscall0(FN_CM3_MATCH_ENGINE_PROCESS_INJURED_PLAYERS, m);
                    }
                    continue 'instante;
                }
                // the pending shot and the marked contest
                let mut done = false;
                if read_i8(m + engine::BALL_TRANSIT_TICKS) != 0 {
                    write_u8(m + engine::BALL_TRANSIT_TICKS, read_u8(m + engine::BALL_TRANSIT_TICKS).wrapping_sub(1));
                    if read_i8(m + engine::BALL_TRANSIT_TICKS) == 0 && read_i8(m + engine::BALL_HEIGHT) == 4 && read_usize(m + engine::BALL_RECEIVER) == 0 {
                        covered!("loop contest scheduled");
                        call_thiscall2(FN_CM3_MATCH_ENGINE_RESOLVE_BALL_CHALLENGE, m, read_i8(m + engine::TRANSIT_TARGET_X) as u8 as u32, read_i8(m + engine::TRANSIT_TARGET_Y) as u8 as u32);
                        done = true;
                    }
                }
                let c = read_usize(m + engine::BALL_RECEIVER);
                if !done && read_i8(m + engine::BALL_TRANSIT_TICKS) == 0 && c != 0 {
                    let shoot = |c: usize| call_thiscall3(FN_MATCH_PLAYER_RECEIVE_BALL, c, read_i16(m + engine::PASS_POWER) as u16 as u32, read_i8(m + engine::TRANSIT_ORIGIN_X) as u8 as u32, read_i8(m + engine::TRANSIT_ORIGIN_Y) as u8 as u32);
                    if read_i8(c + match_player::CELL_X) == read_i8(m + engine::BALL_X) && read_i8(c + match_player::CELL_Y) == read_i8(m + engine::BALL_Y) {
                        shoot(c);
                    } else if c == read_usize(m + engine::SET_PIECE_TAKER) && read_i8(c + match_player::BUSY) == 0 && read_i8(c + match_player::MOMENT_ANTICIPATION) != 0 && read_i8(c + match_player::MOMENT_MOVEMENT) != 0 {
                        covered!("loop taker approaches");
                        write_u8(m + engine::BALL_TRANSIT_TICKS, 1);
                        call_thiscall1(FN_MATCH_PLAYER_CHOOSE_ATTACKING_OFF_BALL_MOVE, c, 1);
                        write_u8(m + engine::BALL_TRANSIT_TICKS, 0);
                        let c2 = MatchPlayer(read_usize(m + engine::BALL_RECEIVER));
                        if c2.addr() == c && c2.cell_x() == read_i8(m + engine::BALL_X) && c2.cell_y() == read_i8(m + engine::BALL_Y) {
                            shoot(c2.addr());
                        }
                    }
                }
                if read_i8(m + engine::RESTART_TYPE) != 0 || read_i8(m + engine::GOLDEN_GOAL_SCORED) != 0 {
                    acrescimos();
                    continue 'instante;
                }
                if read_usize(m + engine::ACTION_FIRST_PLAYER) != 0 {
                    continue 'instante;
                }
                let q = list(i);
                let action = read_i16(q + match_player::ACTION);
                if (action == 0x104 || action == 0x76) && i < 0x16 {
                    covered!("loop enters the list");
                    let k = read_i8(m + engine::ACTIVE_LIST_COUNT);
                    write_usize(m + engine::ACTIVE_LIST + k as isize as usize * 4, q);
                    write_u8(m + engine::ACTIVE_LIST_COUNT, (k + 1) as u8);
                }
                call_thiscall0(FN_CM3_MATCH_ENGINE_UPDATE_OFFSIDE_LINES, m);
                if vx != read_i8(m + engine::BALL_X) || vy != read_i8(m + engine::BALL_Y) {
                    update_nearest_to_ball(Engine(m));
                    vx = read_i8(m + engine::BALL_X);
                    vy = read_i8(m + engine::BALL_Y);
                }
            }
            i += 1;
        }
    }
    1
}

/// the side is losing on aggregate (`exe::cm3_match_engine_get_goal_margin` without bonus) or, in a first leg with no third phase and no qualified
/// side, level
/// Original: `behind_on_aggregate` (0x6d5950, match_eng.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn behind_on_aggregate(m: usize, side: i8) -> u8 {
    let (mut home, mut away, mut classificado, mut ida, mut fase3) = (0i8, 0i8, 0u8, 0u8, 0u8);
    aggregate_score(m, side, &mut home, &mut away, &mut classificado, &mut ida, &mut fase3, 0);
    if home < away {
        return 1;
    }
    (ida != 0 && fase3 == 0 && classificado == 0 && home <= away) as u8
}

/// the first active teammate in the deep attack (`player_limit`), central (`x_off_centre`) and unpressed
/// (`pressure_on_player_with`)
/// Original: `free_teammate` (0x6d5a70, match_eng.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn free_teammate(m: usize, p: usize) -> usize {
    let l = side_of_player(MatchPlayer(p));
    for k in 0..20 {
        let j = Engine(m).player(l, k);
        if j.position() < 0 || player_limit(j.addr()) == 0 || x_off_centre(j.addr()) != 0 {
            continue;
        }
        let mut sum = 0i16;
        if pressure_on_player_with(Engine(m), j, &mut sum, 0, &mut |_, _| {}) == 0 {
            return j.addr();
        }
    }
    0
}

/// Os locais do chute (`shoot`) que o desfecho (gol, defesa, rebote) le: pelo deslocamento na pilha.
pub(crate) struct ShotLocals {
    pub(crate) p: usize,
    pub(crate) m: usize,
    pub(crate) g: usize,
    pub(crate) side: i8,
    pub(crate) kind: u8,
    pub(crate) a1: u32,
    pub(crate) v: i32,
    pub(crate) v0: u32,
    pub(crate) sound: u32,
    pub(crate) mode: u8,
    pub(crate) count: i8,
    pub(crate) list: usize,
    pub(crate) d: f32,
    pub(crate) l10: u8,
    pub(crate) l11: u8,
    pub(crate) l14: u8,
    pub(crate) l16: i8,
    pub(crate) l17: u8,
    pub(crate) l18: bool,
    pub(crate) l19: bool,
    pub(crate) l1a: bool,
    pub(crate) l1b: i8,
    pub(crate) l20: u8,
    pub(crate) l25: u8,
    pub(crate) l28: i8,
    pub(crate) l38_before: i16,
    pub(crate) l40: i16,
    pub(crate) l50: i8,
    pub(crate) l54: i8,
    pub(crate) l58: i16,
    pub(crate) l5c: i32,
    pub(crate) l60: i32,
    pub(crate) l64: i32,
    pub(crate) l68: u32,
    pub(crate) e: usize,
    pub(crate) l8c: i16,
    pub(crate) l12: i8,
    pub(crate) l13: i8,
    pub(crate) l15: u8,
    pub(crate) l26: u8,
    pub(crate) l4e: u8,
    pub(crate) l4f: u8,
}

/// Sends a 7-argument commentary call (0x6d6f70) through the tape, packing code | a7 << 16 and a5 | a6 << 8.
pub(crate) fn narrate_packed7(call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, m: usize, code: u32, a3: u32, a4: u32, a5: u32, a6: u32, a7: i8) {
    let m = Engine(m);
    unsafe {
        let narr = m.commentator();
        call(FN_MATCH_EVENTS_ADD_EVENT, narr, [(code & 0xffff) | (a7 as u8 as u32) << 16, m.addr() as u32, a3, a4, (a5 & 0xff) | (a6 & 0xff) << 8]);
    }
}

/// `shoot` (MATCH_PLAYER shoot) with outside calls injected: the full shot of player p by type, value, commentary and
/// mode (play, no challenger, shootout, set piece, retake).
#[allow(clippy::too_many_arguments, clippy::cognitive_complexity)]
pub(crate) unsafe fn shoot_with(p: usize, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: usize, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let m = read_usize(p + match_player::ENGINE);
    let lado = read_i8(p + match_player::SIDE);
    let tipo = a1 as u8;
    let mut v = a2 as i32;
    let mut som = a3;
    let mut modo = a4 as u8;
    let n7 = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32, a6: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, a5, a6, a7);
    // 0x7002f0: dois campos -1; 0x70a860: tres
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, 0xff, 0xff, a7);
    let l60 = read_i32(m + engine::MOMENTUM_B);
    let l5c = read_i32(m + engine::MOMENTUM_A);
    let target_y = if lado == 0 { 0xb } else { 0 };
    let d = distance_to_point(p, 4, target_y);
    let (l58, l50, l54) = (read_i16(p + match_player::SHOT_QUALITY), read_i8(p + match_player::CELL_X), read_i8(p + match_player::CELL_Y));
    let l8c = read_i16(p + match_player::ACTION);
    let mut l64: i32 = 0xf0;
    let v0 = a2;
    let mut l28: i8 = 6;
    let l25 = how_many_mark(m, p);
    let minute = (read_i16(m + engine::CLOCK) as i32 / 11) as i16;
    let l16 = minute as i8;
    write_u8(m + engine::LAST_SHOT_SIDE, lado as u8);
    write_i16(m + engine::LAST_SHOT_MINUTE, minute);
    let l18 = !((read_i32(m + engine::MOMENTUM_B) as f64) < read_f64(rdata::F64_1680));
    let l1b = ((ftol(d as f64 * read_f32(rdata::F32_9) as f64 + read_f64(rdata::F64_2_5)) as i8 as i32 / 5) * 5) as i8;
    if tipo == 0x39 || tipo == 3 {
        l28 = 5;
    }
    if tipo == 0x33 {
        l64 = 0x78;
    }
    let d2 = distance_to_point(p, 4, target_y);
    let mut l7c = 0u16;
    let mut l10 = classify_move(p, tipo as i8 as i16, l50, l54, 4, if lado == 1 { 0 } else { 0xb }, (d2 as f64 + read_f64(rdata::F64_1)) as f32, &mut l7c);
    write_i16(p + match_player::SHOT_QUALITY, read_i16(p + match_player::SHOT_QUALITY).wrapping_add(-(l7c as i16 as i32 / 2) as i16));
    let r = random(l7c as i16 as i32);
    v = v.wrapping_sub(r);
    // whoever made the pass gets the shot assist
    let mut l68 = 0u32;
    let q = read_usize(m + engine::ASSIST_CANDIDATE);
    if p == read_usize(m + engine::PASS_RECEIVER) && q != 0 && !matches!(read_i16(p + match_player::ACTION), 0x12 | 0x11) && (read_i16(p + match_player::SPACE_ON_BALL) > -100 || v as i16 > 100) && modo == 1 {
        if !matches!(read_i16(q + match_player::ACTION), 0x34 | 0x37) {
            covered!("shot assist");
            write_u8(q + 3, read_u8(q + 3).wrapping_add(1));
            write_i16(q + match_player::MATCH_RATING, read_i16(q + match_player::MATCH_RATING).wrapping_add((read_i16(p + match_player::SPACE_ON_BALL) as i32 / 3 + 0xe1) as i16));
            write_i32(m + engine::MOMENTUM_A, read_i32(m + engine::MOMENTUM_A).wrapping_add(0x113));
        }
        l68 = 1;
    }
    let g = hold_position_one(m, (lado == 0) as i8);
    if g == 0 {
        // simplification: the original stops the game (match_pl.cpp line 0x2e0b); without a goalkeeper there is no shot
        linha("engine: shoot: no goalkeeper");
        std::process::abort();
    }
    let l1c: u8 = match tipo {
        0x16 | 0x39 => 0,
        0x17 | 0x1a | 0x1b => 1,
        0x18 | 0x19 | 0x1c => (random(3) != 0) as u8,
        0x3a => (random(4) == 0) as u8,
        _ => random(2) as u8,
    };
    let (mut l20, mut l14) = (0u8, 0u8);
    let mut l38 = goalkeeper_save(g, l50, l54, l1c, tipo as i8, &mut l20, &mut l14) as i16 as i32;
    let (mut l19, mut l1a) = (false, false);
    if l14 == 0 {
        if l38 as i16 > 0x177 {
            l1a = true;
        } else if l38 as i16 > 0x104 {
            l19 = true;
        }
    }
    // o desafiante
    let (mut l4c, mut l4d, mut l70, mut l30, mut l84) = (0u8, 0u8, 0i16, 0i8, 0i8);
    let e = if read_i8(m + engine::BALL_HEIGHT) != 4 && modo != 4 && tipo != 0x33 && tipo != 0x35 {
        opposition_challenge(m, p, lado, 0x6d, &mut l4c, &mut l4d, &mut l70, &mut l30, &mut l84, l20)
    } else {
        0
    };
    tackle_injury_with(Engine(m), MatchPlayer(p), 0x6d, e, l30 as i16, 0, call);
    if e != 0 {
        let mut penalty = false;
        let mut l44 = 0u8;
        'contest: {
            if l70 < read_i16(p + match_player::BALL_CONTROL) {
                // no foul: the clean contest
            } else {
                let (mut l88, mut l74) = (0u8, 0i8);
                let mut l2c = foul_in_engine(m, e, p, l30, -1, &mut l88, &mut l74, &mut l44);
                if read_i8(m + engine::LIVE_MATCH) != 0
                    && is_in_attacked_box(lado, read_i8(e + match_player::CELL_X), read_i8(e + match_player::CELL_Y))
                    && (special_code(l30) != 0 || l44 != 0 || random(read_i16(e + match_player::MATCH_TEMPER) as i32) < -10)
                    && random(3) != 0
                {
                    n7(call, event::PENALTY_CLAIM_SOUND, read_u8(e + match_player::COMMENTARY_ID) as u32 , read_u8(e + match_player::SIDE) as u32 , 0xff, 0xff, 0);
                }
                if l2c != 0 {
                    if random(0x32) == 0 && modo != 4 && l84 == 0 {
                        covered!("shot foul only recorded");
                        record_move(m, l30 as i16 as u16, e as u32, p as u32, 0, l2c, l50 as u8, l54 as u8, l88, l74 as u8);
                        modo = 2;
                        break 'contest;
                    }
                    covered!("shot foul punished");
                    let mut weight = 0f32;
                    engine_punish_move(m, e, p, &mut l2c, l88 as i8, l74, l84 as u8, &mut weight, l44);
                    n7(call, foul_commentary_code(l30), read_u8(e + match_player::COMMENTARY_ID) as u32 , read_u8(e + match_player::SIDE) as u32 , read_u8(p + match_player::COMMENTARY_ID) as u32 , read_u8(p + match_player::SIDE) as u32 , 0);
                    if modo == 4 {
                        // on the kick, the foul becomes a free kick: the shot again (type 0x33)
                        covered!("shot foul on the kick");
                        n7(call, event::RESTART_PENALTY, 0xff, lado as u8 as u32, 0xff, 0xff, 0);
                        let mut t = 0x33i8;
                        let mut s = som as u16;
                        let val = shot_value(p, &mut t, &mut s);
                        let new_sound = (som & 0xffff_0000) | s as u32;
                        call(FN_MATCH_PLAYER_TAKE_SHOT, p, [(a1 & 0xffff_ff00) | t as u8 as u32, val as i16 as i32 as u32, new_sound, 4, 0]);
                        return;
                    }
                    shot_foul_with(Engine(m), MatchPlayer(e), MatchPlayer(p), l2c, l74, l44, l30, weight, call);
                    return;
                }
            }
            penalty = l44 != 0 && (player_band(p, (lado == 0) as u8) as u8 != 0 || l84 != 0);
        }
        // a disputa limpa (0x702675)
        write_i16(e + match_player::ACTION, l30 as i16);
        write_u8(e + 4, read_u8(e + 4).wrapping_add(1));
        let t = table_a(m, e);
        write_i16(e + match_player::MATCH_RATING, read_i16(e + match_player::MATCH_RATING).wrapping_add(if t & 0x30 != 0 && table_a(m, e) & 0x880 != 0 { -0x3b } else { -0x46 }));
        if v as i16 > l70 {
            covered!("shot gets past the challenger");
            write_u8(e + match_player::BUSY, read_u8(e + match_player::BUSY).wrapping_add(l4d));
        } else {
            covered!("shot tackled");
            shot_tackled_with(Engine(m), MatchPlayer(p), MatchPlayer(e), l30, l70, v, l4c, l44, penalty, call);
            return;
        }
    } else if !matches!(tipo, 0x33 | 0x35 | 3 | 0x39) && modo != 4 {
        // no challenger: the approach commentary
        if player_band(p, (lado == 0) as u8) as u8 != 0 && a5 as u8 == 0 && set_piece_code(read_i16(p + match_player::ACTION)) != 0 {
            na(call, event::FINDS_A_GAP, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0);
        } else if random(10) == 0 && (0x14..=0x23).contains(&l1b) && player_band(p, (lado == 0) as u8) as u8 == 0 && read_i8(p + match_player::CELL_X) < 6 && read_i8(p + match_player::CELL_X) > 2 {
            na(call, event::IN_CENTRAL_ATTACK, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, l1b);
        }
    }
    // 0x703634: the shot commentary
    if l10 == read_i8(p + match_player::PREFERRED_FOOT) as u8 && random(10) != 0 {
        l10 = 0xff;
    }
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    if tipo == 3 {
        if a5 as u8 == 0 && e == 0 {
            na(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 7);
        } else {
            som = shot_commentary_by_class(som, l10);
            na(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0);
        }
    } else if tipo == 0x1b || tipo == 0x1a {
        if tg() != 1 {
            na(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0);
        } else if l20 == 4 && distance_to_point(p, read_i8(g + match_player::CELL_X), read_i8(g + match_player::CELL_Y)) as f64 > read_f64(rdata::F64_1_5) {
            covered!("shot goalkeeper off his line");
            n7(call, event::SPOTTED_KEEPER_OFF_HIS_LINE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, read_u8(g + match_player::COMMENTARY_ID) as u32 , (lado == 0) as u32, 0);
            n7(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0);
            l20 = 0;
        } else {
            let new = match som as u16 as i16 as i32 {
                0x1f89 => Some(0x1f8a),
                0x1f8b => Some(0x1f8c),
                0x1fa3 => Some(0x1fa4),
                0x1fa5 => Some(0x1fa6),
                0x1fb1 => Some(0x1fb2),
                0x1fb3 => Some(0x1fb4),
                _ => None,
            };
            if let Some(c) = new {
                som = c;
            }
            l20 = 0;
            n7(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0);
        }
    } else {
        som = shot_commentary_by_class(som, l10);
        na(call, som, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0);
    }
    // 0x703883: o impedimento
    write_i16(p + match_player::ACTION, 0x6d);
    if tipo != 0x33 && tipo != 0x35 && modo == 1 {
        let o = engine_look_for_offside(m, lado, read_i8(p + match_player::CELL_Y), if lado == 0 { 0xb } else { 0 }, p);
        if o != 0 {
            if random(500) != 0 {
                covered!("shot offside recorded");
                record_move(m, 0xffff, o as u32, 0, 0, 8, read_u8(o + match_player::CELL_X), read_u8(o + match_player::CELL_Y), 0xff, 0xff);
                modo = 2;
            } else {
                covered!("shot offside");
                na(call, event::RESTART_OFFSIDE, read_u8(o + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0);
                let k = m + engine::OFFSIDES + (lado as isize * 0x36) as usize;
                write_u8(k + 0, read_u8(k + 0).wrapping_add(1));
                write_u8(o + match_player::OFFSIDES, read_u8(o + match_player::OFFSIDES).wrapping_add(1));
                write_u8(m + engine::BALL_X, read_u8(o + match_player::CELL_X));
                write_u8(m + engine::BALL_Y, read_u8(o + match_player::CELL_Y));
                write_u8(m + engine::RESTART_TYPE, 7);
                write_u8(m + engine::POSSESSION_SIDE, (lado == 0) as u8);
                write_usize(m + engine::BALL_HOLDER, 0);
                return;
            }
        }
    }
    write_u8(m + engine::POSSESSION_SIDE, 0xff);
    write_u8(m + engine::SHOT_PENDING, 0);
    let l40 = read_i16(p + match_player::SPACE_ON_BALL);
    write_i16(p + match_player::SPACE_ON_BALL, 0);
    write_i16(p + match_player::BALL_CONTROL, 0);
    let mut l11 = 0u8;
    if tipo != 0x33 && modo != 4 {
        let strength = if (v as i16) < 0 { 0 } else { v as i16 as i32 };
        l11 = call(FN_CM3_MATCH_ENGINE_CHECK_SHOT_BLOCKED_ON_PATH, m, [l50 as u8 as u32 | (l54 as u8 as u32) << 8, strength as u32, (lado == 0) as u32, l28 as u8 as u32, (tipo == 0x35) as u32]) as u8;
        if read_i8(m + engine::RESTART_TYPE) != 0 {
            return;
        }
    }
    if read_usize(m + engine::BALL_HOLDER) == p {
        write_usize(m + engine::BALL_HOLDER, 0);
    }
    if l11 == 2 {
        // the shot hit someone on the way
        covered!("shot blocked");
        let q = read_usize(m + engine::SHOT_BLOCKER);
        if l28 == 5 {
            na(call, event::RICHOCHET_SHOT_GOAL_HEADER, read_u8(q + match_player::COMMENTARY_ID) as u32 , read_u8(q + match_player::SIDE) as u32 , 5);
        } else {
            na(call, event::RICHOCHET_SHOT_GOAL, read_u8(q + match_player::COMMENTARY_ID) as u32 , read_u8(q + match_player::SIDE) as u32 , l28);
        }
        let s1 = random(2000);
        let s2 = random(1000);
        v = v.wrapping_add(s2.wrapping_sub(s1));
        write_i16(p + match_player::SHOT_QUALITY, 0);
    }
    // the outcome class
    let has = l1c != 0;
    l10 = if v as i16 > l64 as i16 {
        if random(v as i16 as i32) < 10 { 0xe + has as u8 } else { 1 }
    } else if (v as i16) < 10 {
        if has { if random(4) != 0 { 3 } else { 4 } } else { 2 }
    } else {
        let dif = l64 as i16 as i32 - v as i16 as i32;
        if dif > 0x3c {
            if has { if random(4) != 0 { 6 } else { 7 } } else { 5 }
        } else if dif > 0x19 {
            8 + has as u8
        } else if dif > 0xe {
            0xa + has as u8
        } else {
            0xc + has as u8
        }
    };
    let in_the_target = matches!(l10, 1 | 0xe | 0xf);
    match modo {
        3 | 4 => {
            let k = m + engine::SHOOTOUT_SHOTS + lado as isize as usize;
            write_u8(k + 0, read_u8(k + 0).wrapping_add(1));
        }
        1 => {
            if tipo == 0x33 {
                write_u8(p + match_player::PENALTIES_TAKEN, read_u8(p + match_player::PENALTIES_TAKEN).wrapping_add(1));
            }
            let q = read_usize(m + engine::SHOT_BLOCKER);
            if tipo == 0x33 || q == 0 || (read_i8(q + match_player::CELL_X) == 4 && (read_i8(q + match_player::CELL_Y) == 0 || read_i8(q + match_player::CELL_Y) == 0xb)) {
                write_u8(p + match_player::SHOTS, read_u8(p + match_player::SHOTS).wrapping_add(1));
                write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(if tipo != 0x33 { -150 } else { -1000 }));
                if in_the_target {
                    write_u8(p + match_player::SHOTS_ON_TARGET, read_u8(p + match_player::SHOTS_ON_TARGET).wrapping_add(1));
                    let k: i32 = if tipo != 0x33 { 0xdc } else { 400 };
                    if l10 == 0xe || l10 == 0xf {
                        write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(ftol(k as f64 * read_f64(rdata::F64_0_5)) as i16));
                    } else {
                        write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(k as i16));
                    }
                }
            }
            if !in_the_target {
                let di = (read_i16(p + match_player::SHOT_QUALITY).wrapping_sub(v as i16).wrapping_add(0xf0)).clamp(0, 200);
                write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_sub(di));
                if random(read_i8(read_usize(p + match_player::STAFF) + staff::PRESSURE) as i32) == 0 && adjust_17(p, (-(di as i32 / 50)) as i8) != 0 {
                    match_performance(p, 0);
                }
            }
        }
        _ => {}
    }
    if l11 == 1 {
        // the ball stopped on the way
        let (bx, by) = (read_i8(m + engine::BALL_X), read_i8(m + engine::BALL_Y));
        if bx < 0 || by >= 0xc || (bx >= 9 && by < 0) {
            call(FN_CM3_MATCH_ENGINE_BALL_OUT_OF_PLAY, m, [(lado == 0) as u32, 0, 0, 0, 0]);
        }
        write_u8(m + engine::SHOT_REBOUND, 1);
        return;
    }
    if lado == 1 {
        write_u8(m + engine::BALL_X, 4);
        write_u8(m + engine::BALL_Y, 0);
    } else if lado == 0 {
        write_u8(m + engine::BALL_X, 4);
        write_u8(m + engine::BALL_Y, 0xb);
    }
    l64 = l1b as i32;
    if l1b as i32 > random(0xf) + 0x19 {
        // long shot: everyone decides again with dead ball 5
        covered!("shot from distance");
        let stored = read_u8(m + engine::BALL_HEIGHT);
        write_u8(m + engine::BALL_HEIGHT, 5);
        for l in 0..2i8 {
            for k in 0..20 {
                let j = Engine(m).player(l, k).addr();
                if (0..=10).contains(&read_i8(j + match_player::POSITION)) && read_i8(j + match_player::BUSY) == 0 && j != p {
                    call(FN_MATCH_PLAYER_TAKE_TURN, j, [0; 5]);
                }
            }
        }
        write_u8(m + engine::BALL_HEIGHT, stored);
    }
    if l20 != 0 {
        if modo == 1 && tg() == 1 {
            write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_sub(800));
            if random(read_i8(read_usize(g + match_player::STAFF) + staff::PRESSURE) as i32 * 20 + 10) == 0 {
                let r = random(3);
                adjust_17(g, (r as u8).wrapping_neg() as i8);
            }
            match_performance(g, 0);
        }
        if (lado == 0 && read_i8(p + match_player::CELL_X) > read_i8(g + match_player::CELL_X)) || (lado == 1 && read_i8(p + match_player::CELL_X) < read_i8(g + match_player::CELL_X)) {
            v = random(400).wrapping_add(v).wrapping_add(0xbe);
        } else {
            v = v.wrapping_add(0xbe);
        }
    }
    if read_usize(m + engine::SHOT_BLOCKER) == g {
        l38 = 0;
    }
    if tipo == 0x39 {
        write_u8(p + match_player::BUSY, read_u8(p + match_player::BUSY).wrapping_add(2));
    }
    let (mut l12, mut l13, mut l26, mut l4e, mut l4f) = (0i8, 0i8, 0u8, 0u8, 0u8);
    aggregate_score(m, lado, &mut l12, &mut l13, &mut l26, &mut l4e, &mut l4f, 1);
    let l38_antes = l38 as i16;
    l38 = (l38 as i16 as i32) - if l14 != 0 { 100 } else { 0 } - read_i16(p + match_player::SHOT_QUALITY) as i32 + v as i16 as i32 - 0x64;
    let factor = match tipo {
        5 => read_f32(rdata::F32_5_5),
        0x17 | 0x1c => read_f32(rdata::F32_1_5),
        0x18 => read_f32(rdata::F32_2_5),
        0x19 => read_f32(rdata::F32_1_75),
        0x1a | 0x39 => read_f32(rdata::F32_2_25),
        0x1b => read_f32(rdata::F32_2),
        0x35 => read_f32(rdata::F32_3),
        0x3a => read_f32(rdata::F32_0_5),
        _ => read_f32(rdata::F32_1),
    } as f64;
    let gain = if l38 < 0 { l38 as f64 / factor } else { l38 as f64 * factor };
    write_i32(m + engine::MOMENTUM_B, read_i32(m + engine::MOMENTUM_B).wrapping_add(ftol(gain)));
    let c = ShotLocals {
        p, m, g, side: lado, kind: tipo, a1, v, v0, sound: som, mode: modo, count: a5 as u8 as i8, list: a6, d, l10, l11, l14, l16,
        l17: 0, l18, l19, l1a, l1b, l20, l25, l28, l38_before: l38_antes, l40, l50, l54, l58, l5c, l60, l64, l68,
        e, l8c, l12, l13, l15: 0, l26, l4e, l4f,
    };
    if in_the_target {
        shot_on_target_with(c, call);
        return;
    }
    shot_off_target_with(&c, call);
}

/// Maps a shot commentary code to its class variant (0x1f86, 0x1f8e, 0x1f93, 0x1f96, 0x1f99 become the next code, +1
/// when class is non-zero); class 0xff keeps it.
pub(crate) fn shot_commentary_by_class(sound: u32, class: u8) -> u32 {
    if class == 0xff {
        return sound;
    }
    let k = (class != 0) as u32;
    match sound as u16 as i16 as i32 {
        0x1f86 => 0x1f87 + k,
        0x1f8e => 0x1f8f + k,
        0x1f93 => 0x1f94 + k,
        0x1f96 => 0x1f97 + k,
        0x1f99 => 0x1f9a + k,
        _ => sound,
    }
}

/// The challenger's foul on the shot (part of `shoot`): penalty or free kick, card, narration and disposition loss for
/// the fouled player.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn shot_foul_with(m: Engine, e: MatchPlayer, p: MatchPlayer, kind: u8, grav: i8, advantage: u8, play: i8, weight: f32, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let side = p.side();
    let n7 = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32| narrate_packed7(call, m.addr(), code, a3, a4, 0xff, 0xff, 0);
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32| narrate_packed7(call, m.addr(), code, a3, a4, 0xff, 0xff, 0);
    let nb = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a4: u32| narrate_packed7(call, m.addr(), code, 0xff, a4, 0xff, 0xff, 0);
    let colour: i32 = match kind {
        2 => 0x1ff9,
        3 => 0x1ff7,
        4 => 0x1ff8,
        5 => 0x1ff6,
        _ => {
            if grav as i32 > random(7) + 2 { 0x210a } else { -1 }
        }
    };
    let sound: u32;
    if kind == 7 {
        sound = 0x1f79;
        m.set_restart_type(restart::INDIRECT_FREE_KICK);
    } else if is_in_attacked_box(side, p.cell_x(), p.cell_y()) {
        covered!("shot penalty");
        if colour as i16 == -1 {
            match random(4) {
                0 => n7(call, event::PENALTY_APPEAL_TURNED_BUT_GIVEN_BY_LINESMAN, 0xff, side as u8 as u32),
                1 => n7(call, event::PENALTY_APPEAL_GIVEN_ALSO_BY_LINESMAN, 0xff, side as u8 as u32),
                _ => {}
            }
        }
        sound = 0x1f7a;
        m.set_restart_type(restart::PENALTY);
        m.set_fouled_player(p.addr());
        e.set_match_rating((e.match_rating()).wrapping_sub(500));
        if random(e.staff().pressure() as i32) == 0 {
            let r = random(10);
            if adjust_17(e.addr(), (r as u8).wrapping_neg() as i8) != 0 {
                match_performance(e.addr(), 0);
            }
        }
    } else {
        sound = 0x1f79;
        m.set_restart_type(restart::FREE_KICK);
    }
    m.set_ball_x(((p.cell_x() as u8)) as i8);
    m.set_ball_y(((p.cell_y() as u8)) as i8);
    m.set_possession_side(((p.side() as u8)) as i8);
    m.set_ball_holder(MatchPlayer((0) as usize));
    if sound == 0x1f7a {
        n7(call, event::RESTART_PENALTY, 0xff, side as u8 as u32);
    }
    let sent_off = matches!(kind, 3..=6);
    if colour as i16 > -1 {
        if random(4) == 0 {
            let x = random(grav as i32);
            if x > random(0x14) {
                let t = m.r#match();
                let club = Club(read_usize(t + (if e.side() == 0 { 0x20 } else { 0x1c })));
                let k = club.nation();
                if !k.is_null() && k.first_language() == language::ENGLISH {
                    n7(call, event::SILENT_OFF_OFF_OFF, 0, 0);
                }
            }
            n7(call, event::REFEREE_CALLS_PLAYER_OVER, e.commentary_id() as u32 , (e.side() as u8) as u32);
        }
        n7(call, colour as u32, e.commentary_id() as u32 , (e.side() as u8) as u32);
        if sent_off {
            covered!("shot sending off");
            player_left_pitch_with(m, e, 0, call);
        }
    }
    if sound != 0x1f7a {
        let c = MatchPlayer(choose_taker(m.addr(), side, m.restart_type(), 0));
        if c.is_null() {
            n7(call, sound, 0xff, side as u8 as u32);
        } else {
            if kind == 7 {
                n7(call, event::RESTART_INDIRECT_FREEKICK, c.commentary_id() as u32 , side as u8 as u32);
            } else {
                n7(call, sound, 0xff, side as u8 as u32);
            }
            if sound == 0x1f79 && advantage == 0 {
                if kind == 7 {
                    if near_goal(p.addr()) != 0 && player_band(p.addr(), (side == 0) as u8) as u8 == 0 {
                        n7(call, event::FREE_KICK_CHANCE_INDIRECT, c.commentary_id() as u32 , side as u8 as u32);
                    }
                } else if off_centre(p.cell_x()) != 0 && near_goal(p.addr()) != 0 {
                    na(call, event::FREE_KICK_CHANCE_WIDE, c.commentary_id() as u32 , side as u8 as u32);
                } else if near_goal(p.addr()) != 0 {
                    na(call, event::FREE_KICK_CHANCE_CENTRAL, c.commentary_id() as u32 , side as u8 as u32);
                }
            }
        }
    }
    if special_code(play) == 0 {
        let extra = sent_off || sound == 0x1f7a;
        let zero = (side == 0) as u32;
        if advantage != 0 {
            na(call, event::LOOKED_LIKE_A_DIVE, p.commentary_id() as u32 , side as u8 as u32);
            if kind == 4 || kind == 5 {
                e.set_sent_off(1);
            }
            if extra && random(2) == 0 {
                nb(call, event::TEAM_ARGUES_WITH_REFEREE, zero);
            }
        } else if random(9) == 0 {
            nb(call, event::HARSH_DECISION, zero);
            if random(3) == 0 {
                nb(call, event::REFEREES_A_WANKER, zero);
            }
            if extra && random(2) == 0 {
                nb(call, event::TEAM_ARGUES_WITH_REFEREE, zero);
            }
        }
        apply_to_team(m.addr(), e.addr(), weight);
        call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, e.addr(), [0; 5]);
    }
    e.set_match_rating((e.match_rating()).wrapping_sub(0x19));
}

/// The challenger won the ball on the shot (part of `shoot`, from 0x702f35 to 0x70353b): commentary, control or ball
/// deflection, and the shooter's delay (+0x2b) and gains.
///
/// The commentary (in his own area, 1 in 2, the foul one and 0x20e8/0x20ea/0x20eb; otherwise by incident, with the save
/// 0x70d430 on incident 1); he controls it (`take_ball`, 0x70a890 with rating − shot − 200), the ball deflects below the
/// incident's threshold (`exe::cm3_match_engine_move_ball_to_cell`) or he aims for the side of the pitch; then the gains and the +0x2b of the player who
/// shot.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn shot_tackled_with(m: Engine, p: MatchPlayer, e: MatchPlayer, play: i8, rating: i16, v: i32, a: u8, advantage: u8, penalty: bool, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let side = p.side();
    let n7 = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32, a6: u32| narrate_packed7(call, m.addr(), code, a3, a4, a5, a6, 0);
    let nb = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a4: u32| narrate_packed7(call, m.addr(), code, 0xff, a4, 0xff, 0xff, 0);
    let narrated = (special_code(play) != 0 || advantage != 0 || random(e.match_temper() as i32) < -10)
        && player_band(e.addr(), e.side() as u8) as u8 != 0
        && random(2) == 0;
    if narrated {
        covered!("shot tackle narrated in the box");
        n7(call, foul_commentary_code(play), e.commentary_id() as u32 , (e.side() as u8) as u32 , p.commentary_id() as u32 , (p.side() as u8) as u32);
        let zero = (e.side() == 0) as u32;
        match random(0x32) {
            0 => nb(call, event::PENALTY_APPEAL_GIVEN_BUT_OVERULED_BY_LINESMAN, zero),
            1 => nb(call, event::PENALTY_APPEAL_TURNED_ALSO_BY_LINESMAN, zero),
            _ => nb(call, event::PENALTY_APPEAL_TURNED_DOWN, zero),
        }
    } else {
        let code = match play {
            1 => {
                covered!("shot goalkeeper tackle");
                if save_shot_injected(e, (rating as i32).wrapping_sub(v) as i16, call) == 0 {
                    return;
                }
                0
            }
            0x13 | 0x21 | 0x2d => 0x1f62,
            0x22 | 0x2c => 0x2150,
            0x29 => 0x1f61,
            0x2a | 0x2b => 0x1f64,
            0x15 | 0x2e => {
                let r = random(6);
                if (r as f64 + e.jumping() as f64 + read_f32(rdata::F32_3) as f64) < p.jumping() as f64 { 0x2164 } else { 0x1f5d }
            }
            _ => 0,
        };
        if code != 0 {
            n7(call, code, e.commentary_id() as u32 , (e.side() as u8) as u32 , p.commentary_id() as u32 , (p.side() as u8) as u32);
        }
    }
    call(FN_MATCH_PLAYER_TAKE_POSSESSION, e.addr(), [0; 5]);
    write_19c(e.addr(), (rating as i32).wrapping_sub(v).wrapping_sub(200) as i16);
    let mut controlled = false;
    let limit: i16 = match play {
        0x13 => 400,
        0x21 | 0x2d => 0xfa,
        _ => 100,
    };
    if e.ball_control() < limit && m.ball_height() != ball_height::IN_THE_AIR && m.ball_height() != ball_height::HELD_BY_GOALKEEPER {
        covered!("shot ball breaks loose");
        call(FN_CM3_MATCH_ENGINE_MOVE_BALL_TO_CELL, m.addr(), [((p.cell_x() as u8) as u32), ((p.cell_y() as u8) as u32), 1 | ((side == 0) as u32) << 8, 0, 0]);
        if m.restart_type() == restart::OPEN_PLAY {
            let mut k = 3;
            let (c10d, c10c) = (e.moment_work_rate(), e.moment_agility());
            k -= (c10d as i32 > random(10)) as i32;
            k -= (c10c as i32 > random(10)) as i32;
            e.set_busy((random(k) as u8) as i8);
            controlled = true;
        } else if penalty {
            call(FN_MATCH_PLAYER_HANDLE_SUSPECTED_DIVE, p.addr(), [0; 5]);
        }
    } else {
        if m.ball_height() < 4 && m.ball_height() > -1 {
            m.set_ball_height(ball_height::ON_GROUND);
        }
        let (x, y) = (p.cell_x(), p.cell_y());
        if e.side() == 0 && m.ball_height() != ball_height::HELD_BY_GOALKEEPER {
            aim_set_facing_direction(e.addr(), x, y, 4, if y < 9 { y + 3 } else { 11 });
        } else {
            aim_set_facing_direction(e.addr(), x, y, 4, if y > 3 { y - 3 } else { 0 });
        }
    }
    e.set_tackles_won((e.tackles_won()).wrapping_add(1));
    let me = e.engine();
    let t = || if !me.is_null() { table_a(me.addr(), e.addr()) } else { 0 };
    let gain: i16 = if controlled { 0x78 } else { 0xc8 };
    let far = t() & 4 == 0 && t() & 2 == 0;
    e.set_match_rating((e.match_rating()).wrapping_add(if far { gain << 1 } else { gain }));
    p.set_busy((((p.busy() as u8)).wrapping_add(a)) as i8);
    if player_band(p.addr(), (side == 0) as u8) as u8 != 0 {
        e.set_key_tackles((e.key_tackles()).wrapping_add(1));
    }
    if controlled && random(7) == 0 {
        narrate_packed7(call, m.addr(), event::BALL_GOES_LOOSE, e.commentary_id() as u32 , (e.side() as u8) as u32 , 0xff, 0xff, 0);
    }
}

/// True if the player's record name (+0x69 -> +8) is "Shearer" (his special goal celebration).
pub(crate) unsafe fn is_shearer(p: MatchPlayer) -> bool {
    let sheet = p.staff();
    let name = *((sheet.addr() + staff::SECOND_NAME) as *const *const u8);
    std::ffi::CStr::from_ptr(name as *const std::ffi::c_char).to_bytes() == b"Shearer"
}

/// Narrates the first of the given highlight codes that MATCH_PLAYER highlight (`player_highlight`) accepts for player q; returns
/// whether one was narrated.
pub(crate) unsafe fn narrate_first_highlight(call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, m: usize, q: usize, a4: u32, codes: &[u32]) -> bool {
    let q = MatchPlayer(q);
    for &c in codes {
        if player_highlight(q.addr(), c) != 0 {
            narrate_packed7(call, m, c, (q.commentary_id() as i8) as u8 as u32, a4, 0xff, 0xff, 0);
            return true;
        }
    }
    false
}

pub(crate) const HIGHLIGHTS_P: [u32; 4] = [0x219e, 0x21b1, 0x21b2, 0x21b7];
pub(crate) const HIGHLIGHTS_R: [u32; 6] = [0x219f, 0x21a0, 0x21b0, 0x21b3, 0x21b4, 0x21b5];
pub(crate) const GOAL_HIGHLIGHTS: [u32; 7] = [0x219f, 0x21a0, 0x21a1, 0x21b0, 0x21b3, 0x21b4, 0x21b5];

/// The shot on target (end of `shoot`): goal by the shot/(save + shot) ratio, else the goalkeeper's save; ratings and
/// narration.
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn shot_on_target_with(mut c: ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, 0xff, 0xff, a7);
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    let adjust = |q: usize, delta: i32| {
        if adjust_17(q, delta as i8) != 0 {
            match_performance(q, 0);
        }
    };
    // the goal by the ratio shot / (save + shot)
    let l6c = (c.l38_before as i32).wrapping_add(c.v as i16 as i32);
    let mut ratio: f32;
    let goal = if l6c != 0 {
        ratio = ((c.v as i16 as i32).wrapping_mul(100) as f64 / l6c as f64) as f32;
        if m != 0 && !(ratio as f64 > read_f32(rdata::F32_68) as f64) && matches!(read_i8(m + 1), 2 | 8) {
            ratio = (ratio as f64 + read_f32(rdata::F32_2) as f64) as f32;
        }
        ratio as f64 > read_f32(rdata::F32_71) as f64
    } else {
        ratio = 0.0;
        false
    };
    if !goal {
        if c.l19 && tg() == 1 {
            write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_add(0x15e));
            if random(read_i8(g + match_player::MATCH_FORM) as i32 * 20 + 0x32) == 0 {
                let r = random(4);
                adjust(g, r);
            }
        } else if c.l1a && tg() == 1 {
            write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_add(0x258));
            if random((read_i8(g + match_player::MATCH_FORM) as i32 + 1) * 20) == 0 {
                let r = random(7);
                adjust(g, r);
            }
        }
        if !(ratio as f64 > read_f32(rdata::F32_71) as f64) {
            goalkeeper_save_with(c, ratio, call);
            return;
        }
    }
    // o gol (0x706dfd)
    covered!("shot goal");
    let modo = c.mode;
    if modo == 1 {
        if side_of_move(m) as i8 > -1 {
            clear_move(m);
        }
        let k = MatchPlayer(read_usize(m + engine::FOULED_PLAYER));
        if c.kind == 0x33 && !k.is_null() && k.addr() != p {
            k.set_assists((k.assists()).wrapping_add(1));
        }
        let base = m + (lado as isize * 0x36) as usize;
        match read_i8(m + engine::SET_PIECE_KIND) {
            -1 | 7 => *((base + engine::FREE_KICK_PLAY_GOALS) as *mut u8) = read_u8(base + engine::FREE_KICK_PLAY_GOALS).wrapping_add(1),
            3 => *((base + engine::CORNER_GOALS) as *mut u8) = read_u8(base + engine::CORNER_GOALS).wrapping_add(1),
            6 => *((base + engine::DIRECT_FREE_KICK_GOALS) as *mut u8) = read_u8(base + engine::DIRECT_FREE_KICK_GOALS).wrapping_add(1),
            _ => {}
        }
        if marked_moment(m) as u8 != 0 {
            write_u8(m + engine::GOLDEN_GOAL_SCORED, 1);
        }
        if c.kind == 0x33 {
            write_u8(p + match_player::PENALTIES_SCORED, read_u8(p + match_player::PENALTIES_SCORED).wrapping_add(1));
        }
    } else if modo == 3 || modo == 4 {
        shootout_goal_with(&c, call);
        goal_stands_with(&mut c, call);
        return;
    }
    if c.l11 == 0 {
        for o in [0x3d, 0x3f, 0x41, 0x43, 0x45] {
            write_i16(p + o, read_i16(p + o).wrapping_add(1));
        }
        write_u8(p + match_player::GOALS, read_u8(p + match_player::GOALS).wrapping_add(1));
        c.l17 = 1;
    }
    if modo == 1 {
        if c.l11 == 0 {
            if c.kind == 0x33 {
                write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(0x2bc));
            } else {
                write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(0x28a));
                if random((read_i8(p + match_player::MATCH_FORM) as i32 + 1) * 20) == 0 {
                    let r = random(8);
                    adjust(p, r);
                }
            }
            let floor = ((read_u8(p + match_player::GOALS) as u32) as i32 + 5) * 1000;
            if (read_i16(p + match_player::MATCH_RATING) as i32) <= floor {
                write_i16(p + match_player::MATCH_RATING, floor as i16);
            }
        } else {
            write_u8(p + match_player::ASSISTS, read_u8(p + match_player::ASSISTS).wrapping_add(1));
            write_i16(p + match_player::MATCH_RATING, read_i16(p + match_player::MATCH_RATING).wrapping_add(0x113));
            if random(read_i8(p + match_player::MATCH_FORM) as i32 * 20 + 0x32) == 0 {
                let r = random(4);
                adjust(p, r);
            }
            let floor = ftol(((read_u8(p + match_player::ASSISTS) as u32) as f64 * read_f32(rdata::F32_0_5) as f64 + read_f64(rdata::F64_4_5)) * read_f64(rdata::F64_1000)) as i16;
            if read_i16(p + match_player::MATCH_RATING) <= floor {
                write_i16(p + match_player::MATCH_RATING, floor);
            }
        }
        if tg() == 1 {
            // the goalkeeper conceded the goal
            write_u8(g + match_player::GOALS_CONCEDED, read_u8(g + match_player::GOALS_CONCEDED).wrapping_add(1));
            let sheet = Staff(read_usize(g + match_player::STAFF));
            if random(sheet.determination() as i32 + 1) != 0 && random(sheet.pressure() as i32 + 1) != 0 {
                let r = random((read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32 * (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32) as i8;
                let sum = if (r as i32) < (read_u8(p + match_player::GOALS_CONCEDED) as u32) as i32 { read_u8(p + match_player::GOALS_CONCEDED) } else { r as u8 };
                write_u8(g + match_player::FRUSTRATION, read_u8(g + match_player::FRUSTRATION).wrapping_add(sum));
                match_performance(g, 0);
            }
            if c.kind != 0x33 {
                write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_sub(500));
            }
            let di = read_i16(g + match_player::MATCH_RATING);
            if c.l14 != 0 {
                let mut v = (c.d as f64 + read_f64(rdata::F64_0_25)) * read_f64(rdata::F64_NEG_600) * read_f64(rdata::F64_0_5);
                if !(v > read_f64(rdata::F64_NEG_1000)) {
                    v = read_f64(rdata::F64_NEG_1000);
                }
                write_i16(g + match_player::MATCH_RATING, (ftol(v) as i16).wrapping_add(di));
            }
        }
        let q = read_usize(m + engine::ASSIST_CANDIDATE);
        if p == read_usize(m + engine::PASS_RECEIVER) && q != 0 {
            write_u8(q + match_player::ASSISTS, read_u8(q + match_player::ASSISTS).wrapping_add(1));
            write_i16(q + match_player::MATCH_RATING, read_i16(q + match_player::MATCH_RATING).wrapping_add(0x113));
            if c.l68 == 0 && !matches!(read_i16(q + match_player::ACTION), 0x34 | 0x37) {
                write_u8(q + 3, read_u8(q + 3).wrapping_add(1));
                write_i16(q + match_player::MATCH_RATING, read_i16(q + match_player::MATCH_RATING).wrapping_add((read_i16(p + match_player::SPACE_ON_BALL) as i32 / 3 + 0xe1) as i16));
                write_i32(m + engine::MOMENTUM_A, read_i32(m + engine::MOMENTUM_A).wrapping_add(0x113));
            }
        }
    }
    // 0x70717c: the goal commentary
    if c.kind != 0x33 && c.kind != 0x3a && c.l14 == 0 && random(0x32) == 0 && c.l20 == 0 && tg() == 1 {
        na(call, if c.kind == 0x1a { event::GOALIE_CHIP_FAILED_SAVE } else { event::KEEPER_DIVES_TO_NO_AVAIL }, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0);
    }
    na(call, event::GOAL_SCORED, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
    if c.kind == 0x33 {
        na(call, if modo == 1 { event::SCORED_PENALTY } else { event::SCORED_ILLEGAL_PENALTY }, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
    } else {
        write_i32(m + engine::MOMENTUM_A, read_i32(m + engine::MOMENTUM_A).wrapping_sub(read_i32(m + engine::MOMENTUM_B)));
        narrate_goal_with(&mut c, call);
    }
    goal_stands_with(&mut c, call);
}

/// Goal commentary by context (part of `shoot`): comeback, aggregate, Shearer celebration, marker, assist and
/// goalkeeper.
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn narrate_goal_with(c: &mut ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, 0xff, 0xff, a7);
    let n7 = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a5: u32, a6: u32| narrate_packed7(call, m, code, a3, a4, a5, a6, 0);
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    let adjust = |q: usize, delta: i32| {
        if adjust_17(q, delta as i8) != 0 {
            match_performance(q, 0);
        }
    };
    let quem_bloqueou = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| {
        let q = read_usize(m + engine::SHOT_BLOCKER);
        na(call, code, read_u8(q + match_player::COMMENTARY_ID) as u32 , read_u8(q + match_player::SIDE) as u32 , 0);
    };
    let atras = || behind_on_aggregate(m, lado) != 0 && {
        let r = random(10);
        read_i8(read_usize(p + match_player::STAFF) + staff::DETERMINATION) > (r as u8).wrapping_add(0xe) as i8
    };
    let l4786 = read_i32(m + engine::MOMENTUM_B);
    let l4782 = || read_i32(m + engine::MOMENTUM_A) as f64;
    if side_of_move(m) as i8 > -1 || c.mode == 6 || c.mode == 5 {
        // 0x707c86
        if c.l11 == 0 {
            na(call, event::ILLEGAL_GOAL_ONE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        } else {
            quem_bloqueou(call, event::ILLEGAL_GOAL_TWO);
        }
        return;
    }
    if c.l18 && c.l11 == 0 {
        na(call, event::GREAT_SOLO_GOAL, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        if atras() {
            na(call, event::RUSHES_BACK_TO_CENTER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
        return;
    }
    if l4786 > 0x578 {
        let code = if l4782() > read_f64(rdata::F64_1680) {
            0x2013
        } else if l4782() > read_f64(rdata::F64_1080) {
            0x2015
        } else {
            0x201b
        };
        na(call, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        let r = random(8);
        adjust(p, r);
        if atras() {
            na(call, event::RUSHES_BACK_TO_CENTER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
        return;
    }
    if c.l18 && c.l11 != 0 {
        na(call, event::GREAT_PLAY, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        quem_bloqueou(call, if c.mode == 1 { event::GOAL_TWO } else { event::ILLEGAL_GOAL_TWO });
        let r = random(6);
        adjust(p, r);
        return;
    }
    if l4786 > 0x384 {
        na(call, if l4782() > read_f64(rdata::F64_1080) { event::GOOD_MOVE_GOOD_STRIKE } else { event::GOOD_STRIKE }, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        let r = random(6);
        adjust(p, r);
        return;
    }
    if l4782() > read_f64(rdata::F64_1680) {
        na(call, event::GREAT_TEAM_GOAL, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        let r = random(4);
        adjust(p, r);
        return;
    }
    if c.mode != 1 {
        // 0x707bcb
        if c.l11 != 0 {
            quem_bloqueou(call, event::ILLEGAL_GOAL_TWO);
            return;
        }
        na(call, event::ILLEGAL_GOAL_ONE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        if read_i8(m + engine::LIVE_MATCH) != 0 && random(8) == 0 && is_shearer(MatchPlayer(p)) {
            na(call, event::CHANT_SHEARER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
        return;
    }
    if c.l11 != 0 {
        quem_bloqueou(call, event::GOAL_TWO);
        return;
    }
    na(call, event::GOAL_ONE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
    if read_i8(m + engine::LIVE_MATCH) != 0 && random(3) != 0 && is_shearer(MatchPlayer(p)) {
        covered!("shot Shearer goal");
        na(call, event::CHANT_SHEARER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
    }
    // quem marcava o artilheiro
    let markers = how_many_mark(m, p);
    c.l16 = markers as i8;
    if c.kind != 0x35 && markers != 0 {
        let mk = MatchPlayer(who_marks(m, p));
        if mk.is_null() {
            return;
        }
        let minute = (read_i16(m + engine::CLOCK) as i32 / 11) as i8;
        if c.count == 0 {
            if c.e != 0 {
                return;
            }
            if markers == 1 {
                if (mk.action() as i16) != 0x6e && mk.match_rating() < 0x1a5e && *((p + match_player::MATCH_RATING) as *mut i16) > 0x1a5e && minute > 0xf {
                    n7(call, event::LOST_MARKER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, mk.commentary_id() as u32 , (mk.side() as u8) as u32);
                }
            } else if read_i8(p + match_player::MATCH_GRADE) as i32 > 0x1c52 {
                n7(call, event::LOST_MULTIPLE_MARKERS, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, mk.commentary_id() as u32 , (mk.side() as u8) as u32);
            }
            return;
        }
        let (pe, me) = (read_usize(p + match_player::PLAYER), mk.player());
        if c.e == 0 || pe == 0 || me.is_null() || read_i16(p + match_player::MATCH_RATING) <= 0x1a5e || mk.match_rating() >= 0x1c52 || mk.addr() != c.e {
            return;
        }
        if (c.kind == 3 || c.kind == 0x39) && read_i8(pe + player_sheet::JUMPING) > 10 && read_i8(pe + player_sheet::JUMPING) as i32 - me.jumping() as i32 > 3 {
            n7(call, event::MARKER_BEATEN_IN_AIR, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, mk.commentary_id() as u32 , (mk.side() as u8) as u32);
        } else if matches!(c.l8c, 0x70 | 0x6a | 0x69 | 0x12) && read_i8(pe + player_sheet::PLAYER_PACE) > 10 && read_i8(pe + player_sheet::PLAYER_PACE) as i32 - me.player_pace() as i32 > 3 {
            n7(call, event::MARKER_TOO_SLOW, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, mk.commentary_id() as u32 , (mk.side() as u8) as u32);
        } else if minute > 0x3c && opponent_state(p) == 0 && side_state(p) == 1 {
            let k = m + (lado as isize * 0x36) as usize;
            if (read_u8(k + engine::SHOTS) as u32) > 4 && (read_u8(k + engine::POSSESSION_PERCENT_WINDOW) as u32) > 0x41 && (read_u8(k + engine::POSSESSION_PERCENT_MATCH) as u32) > 0x37 {
                n7(call, event::PRESSURE_PAYS_OFF, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp);
            }
        }
        return;
    }
    // 0x707840: the scorer himself, the assist or the goalkeeper
    let tp = if read_usize(p + match_player::ENGINE) != 0 { table_a(read_usize(p + match_player::ENGINE), p) } else { 0 };
    if tp & 0x30 != 0 && role_880(p) == 0 && *((p + match_player::MATCH_RATING) as *mut i16) > 0x1a5e && (read_u8(p + match_player::SHOTS_ON_TARGET) as u32) > 1 {
        na(call, event::NO_ONE_COVERING_MIDFIELDER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        return;
    }
    let q = read_usize(m + engine::ASSIST_CANDIDATE);
    if p == read_usize(m + engine::PASS_RECEIVER) && q != 0 {
        let tq = || if read_usize(q + match_player::ENGINE) != 0 { table_a(read_usize(q + match_player::ENGINE), q) } else { 0 };
        let nq = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| na(call, code, read_u8(q + match_player::COMMENTARY_ID) as u32 , read_u8(q + match_player::SIDE) as u32 , 0);
        if role_880(q) != 0 && tq() & 0x38 != 0 && matches!(read_i16(m + engine::PASS_TYPE), 0x5e | 6 | 7 | 8) {
            if read_i16(q + match_player::MATCH_RATING) <= 0x1a5e {
                return;
            }
            if (read_u8(q + 3) as u32) > 1 && (read_u8(q + match_player::ASSISTS) as u32) > 1 && (read_u8(q + match_player::PASSES) as u32) > 0xa {
                nq(call, event::DEVASTATING_CROSSES);
            } else if (read_u8(q + match_player::PASSES) as u32) > 0xa && (read_u8(q + 3) as u32) > 1 && read_i8(q + match_player::MOMENT_VISION) != 0 {
                nq(call, event::DEVASTATING_CROSS);
            }
            return;
        }
        if role_880(q) == 0 && tq() & 0x30 != 0 && (read_u8(q + match_player::PASSES_COMPLETED) as u32) > 0xa && *((q + match_player::MATCH_RATING) as *mut i16) > 0x1a5e && (read_u8(q + 3) as u32) > 1 && (read_u8(q + match_player::PASSES) as u32) > 0xa && random(2) != 0 && read_i8(q + match_player::MOMENT_VISION) != 0 {
            nq(call, event::CREATIVE_MIDFIELDER);
        }
        return;
    }
    if c.l14 != 0 {
        return;
    }
    let ng = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| na(call, code, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0);
    if c.l20 == 0 && tg() == 1 {
        let r = (random(10) as u8).wrapping_add(5) as i8;
        if read_i8(read_usize(g + match_player::PLAYER) + player_sheet::AGGRESSION) as i32 + (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32 > r as i32 {
            let f = (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32;
            let r2 = (random(10) as u8).wrapping_add(5) as i8;
            if read_i8(read_usize(g + match_player::STAFF) + staff::AMBITION) as i32 + f > r2 as i32 && random(f) != 0 {
                let r3 = (random(10) as u8).wrapping_add(1) as i8;
                if read_i8(p + match_player::FRUSTRATION) as i32 + (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32 > r3 as i32 {
                    ng(call, event::GOALIE_BLAMES_DEFENSE);
                    return;
                }
            }
        }
    }
    if c.l20 != 0 || tg() != 1 {
        return;
    }
    if read_i8(read_usize(g + match_player::PLAYER) + player_sheet::AGGRESSION) >= 0xa || read_i8(read_usize(g + match_player::STAFF) + staff::AMBITION) as i32 >= (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32 + 0xa {
        return;
    }
    let f = (read_u8(g + match_player::GOALS_CONCEDED) as u32) as i32;
    let r = random(5);
    if read_i8(read_usize(g + match_player::STAFF) + staff::PRESSURE) as i32 >= r + f * 2 + 4 || f <= 1 || random(f) == 0 {
        return;
    }
    let r2 = (random(5) as u8).wrapping_add(1) as i8;
    if read_i8(p + match_player::FRUSTRATION) >= r2 {
        return;
    }
    ng(call, event::GOALIE_DESPONDANT);
}

/// Retake (modes 5 and 6): restores engine `engine::MOMENTUM_B`/`engine::MOMENTUM_A` and the shooter's cell and +0x39, optionally undoes the
/// goal, narrates 0x20f7 and shoots again in mode 1.
pub(crate) unsafe fn retake_shot_with(c: &ShotLocals, apply: bool, desfazer: bool, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m) = (c.p, c.m);
    write_i32(m + engine::MOMENTUM_B, c.l60);
    write_i32(m + engine::MOMENTUM_A, c.l5c);
    if apply {
        apply_to_team(m, p, f32::from_bits(0x3fb9999a));
    }
    narrate_packed7(call, m, event::MUST_RETAKE, read_i8(p + match_player::COMMENTARY_ID) as u8 as u32, c.side as u8 as u32, 0xff, 0xff, 0);
    write_i16(p + match_player::SHOT_QUALITY, c.l58);
    if desfazer {
        undo_goal_stats(p);
    }
    call(FN_MATCH_PLAYER_MOVE_TO_GRID_CELL, p, [c.l50 as u8 as u32, c.l54 as u8 as u32, 0, 0, 0]);
    call(FN_MATCH_PLAYER_TAKE_POSSESSION, p, [0; 5]);
    call(FN_MATCH_PLAYER_TAKE_SHOT, p, [c.a1, c.v0, c.sound, 1, 0]);
}

/// Decrements the goal counters of player p (+0x3d..+0x45 words and the +0xc byte) when a goal is disallowed or
/// retaken.
pub(crate) unsafe fn undo_goal_stats(p: usize) {
    let p = MatchPlayer(p);
    for o in [0x3d, 0x3f, 0x41, 0x43, 0x45] {
        let w = (p.addr() + o) as *mut i16;
        *w = (*w).wrapping_sub(1);
    }
    let b = (p.addr() + match_player::GOALS) as *mut u8;
    *b = (*b).wrapping_sub(1);
}

/// Narrates the teammates in the shot's pressure list (0x2154, 0x2155 or 0x2132) by a random draw, then their
/// highlights; returns false if the draw skips it.
pub(crate) unsafe fn narrate_pressure_teammates_with(c: &ShotLocals, k: i32, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) -> bool {
    let (p, m, lado) = (c.p, c.m, c.side);
    let n = c.count as i32;
    if random(n * n + k) == 0 {
        return false;
    }
    let zero = (lado == 0) as u32;
    let reiniciar = || write_u32(c.list + llist::CURSOR, read_u32(c.list + 2));
    if n == 1 {
        reiniciar();
        let r1 = next_list_item(c.list) as usize;
        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_ONE_PLAYER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, 0);
        narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R);
    } else if n == 2 && random(2) != 0 {
        reiniciar();
        let r1 = next_list_item(c.list) as usize;
        let r2 = MatchPlayer(next_list_item(c.list) as usize);
        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_TWO_PLAYERS, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, r2.commentary_id() as u32 , zero, 0);
        if !narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R) {
            narrate_first_highlight(call, m, r2.addr(), zero, &HIGHLIGHTS_R);
        }
    } else {
        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lado as u8 as u32, 0xff, 0xff, 0);
    }
    true
}

/// True when the 0x21c6 "assist against the marker" commentary applies: the marker (0x6d5a10) equals teammate r and the
/// shooter's goals, shots, minute and condition fit.
pub(crate) unsafe fn is_assist_against_marker(c: &ShotLocals, r: usize) -> bool {
    let (p, m) = (c.p, c.m);
    let mk = MatchPlayer(who_marks(m, p));
    !mk.is_null()
        && c.kind != 0x33
        && c.kind != 0x35
        && c.mode == 1
        && read_i8(p + match_player::GOALS) == 0
        && read_i8(p + match_player::ASSISTS) == 0
        && read_i8(p + 3) == 0
        && (read_i8(p + match_player::SHOTS) as u8) < 5
        && (read_i8(p + match_player::SHOTS_ON_TARGET) as u8) < 2
        && c.l16 > (random(0x14) as u8).wrapping_add(0x41) as i8
        && read_i16(p + match_player::MATCH_RATING) < 0x1c52
        && mk.match_rating() > 0x1a5e
        && (read_i8(p + match_player::FRUSTRATION) < 1 || random(read_i8(p + match_player::FRUSTRATION) as i32) == 0)
        && r == mk.addr()
}

/// The goalkeeper's save (part of `shoot`): by ratio he holds, tips for a corner or parries; narration, keeper gains
/// and the ball.
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn goalkeeper_save_with(mut c: ShotLocals, ratio: f32, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, 0xff, 0xff, a7);
    let ng = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| narrate_packed7(call, m, code, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0xff, 0xff, 0);
    let modo = c.mode;
    let class = if ratio as f64 > read_f32(rdata::F32_61) as f64 {
        1
    } else if ratio as f64 > read_f32(rdata::F32_51) as f64 {
        2
    } else {
        3
    };
    covered!(match class {
        1 => "shot defesa rebatida",
        2 => "shot defesa corner",
        _ => "shot defesa segura",
    });
    if class == 3 {
        write_u8(g + match_player::BUSY, read_u8(g + match_player::BUSY).wrapping_add(random(3) as u8));
        write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_add(if c.kind != 0x33 { 200 } else { 1300 }));
    }
    // the start of the commentary: set piece, penalties or free kick
    let mut a_2122 = false;
    if modo == 4 || modo == 3 {
        na(call, event::MISSED_IN_SHOOTOUT, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        if modo == 3 {
            a_2122 = true;
        } else {
            na(call, event::SILENT_MISSED_IN_35_YARD_SHOOTOUT, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
    } else if c.kind == 0x33 {
        if modo == 1 {
            na(call, event::MISSED_PENALTY, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
        a_2122 = true;
    }
    if a_2122 {
        c.l15 = 1;
        ng(call, event::SAVES_PENALTY);
    } else {
        let kind_1a = c.kind == 0x1a && (class != 3 || c.l20 == 0);
        if c.l1a {
            ng(call, if class == 3 { event::GREAT_SAVE_HELD } else { event::GREAT_SAVE_NOT_HELD });
            narrate_first_highlight(call, m, g, read_u8(g + match_player::SIDE) as u32 , &HIGHLIGHTS_R);
        } else if c.l19 {
            ng(call, if class == 3 && kind_1a { event::GOALIE_CHIP_SAVE } else if class == 3 { event::GOOD_SAVE_HELD } else { event::GOOD_SAVE_NOT_HELD });
        } else {
            match class {
                1 => ng(call, event::GOALKEEPER_PARRY),
                2 => ng(call, if c.kind == 0x1a { event::GOALIE_CHIP_SAVE } else { event::GOALKEEPER_TIPPED }),
                _ => {
                    ng(call, if kind_1a { event::GOALIE_CHIP_SAVE } else { event::GOALKEEPER_HELD });
                    narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
                }
            }
        }
    }
    let high = (read_i32(m + engine::MOMENTUM_A) as f64) > read_f64(rdata::F64_1680);
    if class == 1 {
        // rebatida (0x70909d)
        if modo == 5 || modo == 6 {
            retake_shot_with(&c, false, false, call);
            return;
        }
        if modo != 2 {
            write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_add(if c.kind != 0x33 { 140 } else { 1000 }));
        }
        if modo != 1 && modo != 2 {
            return;
        }
        write_u8(g + match_player::BUSY, read_u8(g + match_player::BUSY).wrapping_add((random(3) + 1) as u8));
        call(FN_CM3_MATCH_ENGINE_MOVE_BALL_TO_CELL, m, [(read_u8(m + engine::BALL_X) as u32), (read_u8(m + engine::BALL_Y) as u32), ((lado == 0) as u32) << 8, ((c.kind == 0x33) as u32) << 8, 0]);
        write_u8(m + engine::SHOT_REBOUND, 1);
        if c.l15 != 0 || read_i8(m + engine::RESTART_TYPE) == 0 || modo == 4 {
            return;
        }
        if high || (c.l18 && c.l11 == 0) {
            na(call, event::GREAT_GOAL_DENIED, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        } else if !c.l18 && c.l11 == 0 && c.l1b >= 0x19 && modo == 1 {
            na(call, event::SHOT_DISTANCE_UNLUCKY, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, c.l64 as i8);
        }
        return;
    }
    for code in [0x21a1, 0x21a2] {
        if player_highlight(p, code) != 0 {
            na(call, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
    }
    if class == 2 {
        // for a corner (0x70950f)
        if c.l15 == 0 {
            if high || (c.l18 && c.l11 == 0) {
                na(call, event::GREAT_GOAL_DENIED, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
            }
            if !matches!(modo, 5 | 6 | 2) {
                write_i16(g + match_player::MATCH_RATING, read_i16(g + match_player::MATCH_RATING).wrapping_add(if c.kind != 0x33 { 120 } else { 1000 }));
            }
        }
        if modo == 4 || modo == 3 {
            return;
        }
        if modo == 5 || modo == 6 {
            retake_shot_with(&c, false, false, call);
            return;
        }
        corner_from_shot(&c, call);
        return;
    }
    // segura (0x709afb)
    if c.l15 == 0 {
        if high || (c.l18 && c.l11 == 0) {
            na(call, event::GREAT_GOAL_DENIED, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        } else {
            let limit = 0x12c + if c.l1a { 0x190 } else { 0 } + if c.l19 { 0xc8 } else { 0 };
            if read_i16(p + match_player::SHOT_QUALITY) as i32 > limit || c.kind == 0x3a {
                na(call, event::MISSED_EASY_CHANCE_CLOSE, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, read_i8(p + match_player::GOALS));
            }
            if c.l40 < -0x87 && c.kind != 0x3a {
                narrate_pressure_teammates_with(&c, 3, call);
            }
        }
    }
    if modo == 5 || modo == 6 {
        retake_shot_with(&c, false, false, call);
        return;
    }
    call(FN_MATCH_PLAYER_TAKE_POSSESSION, g, [0; 5]);
}

/// Corner to the opponent after a shot: ball on the shooter's goal line (`engine::BALL_Y`), restart 3 with the shooter's side,
/// narration 0x1f75; aborts on an invalid side.
pub(crate) unsafe fn corner_from_shot(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, lado) = (c.p, c.m, c.side);
    match lado {
        1 => *((m + engine::BALL_Y) as *mut u8) = 0xff,
        0 => *((m + engine::BALL_Y) as *mut u8) = 0xc,
        _ => {
            // simplification: the original stops the game (match_pl.cpp); the side is always 0 or 1
            linha("engine: shoot: invalid side on the corner");
            std::process::abort();
        }
    }
    write_u8(m + engine::POSSESSION_SIDE, read_u8(p + match_player::SIDE));
    write_u32(m + engine::BALL_HOLDER, 0);
    write_u8(m + engine::RESTART_TYPE, 3);
    narrate_packed7(call, m, event::RESTART_CORNER, 0xff, lado as u8 as u32, 0xff, 0xff, 0);
}

/// Goal in a shootout or set-piece kick: +1 on the side's count (`engine::SIDE_STATS` + 0x36 x side), narration 0x2000 and, in
/// shootouts, 0x212e.
pub(crate) unsafe fn shootout_goal_with(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, lado) = (c.p, c.m, c.side);
    let k = (m + engine::SIDE_STATS + (lado as isize * (side_stats::SIZE as isize)) as usize) as *mut u8;
    *k = (*k).wrapping_add(1);
    narrate_packed7(call, m, event::SHOOTOUT_SCORED, read_i8(p + match_player::COMMENTARY_ID) as u8 as u32, lado as u8 as u32, 0xff, 0xff, 0);
    if c.mode == 3 {
        narrate_packed7(call, m, event::SHOOTOUT_SCORED_COMMENT, read_i8(p + match_player::COMMENTARY_ID) as u8 as u32, lado as u8 as u32, 0xff, 0xff, 0);
    }
}

/// Disallowed goal (0x20ed): applies the pending incident (`apply_foul`), narration, team anger factor, shooter tired
/// (0x716e10) and goal stats undone.
pub(crate) unsafe fn disallowed_goal_with(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, lado) = (c.p, c.m, c.side);
    let nb = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| narrate_packed7(call, m, code, 0xff, lado as u8 as u32, 0xff, 0xff, 0);
    covered!("shot goal disallowed");
    nb(call, event::GOAL_DISALLOWED);
    let l = side_of_move(m) as i8;
    apply_pending_foul_with(Engine(m), call);
    let factor: u32;
    if l == lado {
        nb(call, event::HARSH_DECISION);
        if random(c.l13 as i32 - c.l12 as i32 + 3) > 0 {
            nb(call, event::TEAM_ARGUES_WITH_REFEREE);
        }
        factor = 0x40400000;
    } else {
        if (c.l12 == c.l13 || c.l12 as i32 - 1 == c.l13 as i32) && random(0x28) == 0 {
            nb(call, event::TEAM_ARGUES_WITH_REFEREE);
        }
        factor = 0x3fb9999a;
    }
    apply_to_team(m, p, f32::from_bits(factor));
    call(FN_MATCH_PLAYER_REACT_TO_FOUL_DECISION, p, [0; 5]);
    if c.l17 != 0 {
        undo_goal_stats(p);
    }
}

/// After the goal commentary: possible disallowance, milestone and record commentary, the score, comeback and end state
/// (`engine::RESTART_TYPE` = 8).
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn goal_stands_with(c: &mut ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let modo = c.mode;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a3: u32, a4: u32, a7: i8| narrate_packed7(call, m, code, a3, a4, 0xff, 0xff, a7);
    let nb = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a7: i8| narrate_packed7(call, m, code, 0xff, lp, 0xff, 0xff, a7);
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    let anular = |c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| -> bool {
        if random(3) != 0 && side_of_move(m) as i8 > -1 {
            disallowed_goal_with(c, call);
            return true;
        }
        false
    };
    if modo != 3 && modo != 4 {
        match c.l10 {
            0xe => na(call, event::SHOT_HIT_POST_IN, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0),
            0xf => na(call, event::SHOT_HIT_BAR_IN, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0),
            _ => {}
        }
    }
    if anular(c, call) {
        return;
    }
    let minute = read_i16(m + engine::CLOCK) as i32 / 11;
    'final_: {
        if modo == 3 || modo == 4 {
            apply_to_side(m, (lado == 0) as i8, f32::from_bits(0x3fa00000));
            break 'final_;
        }
        if c.l11 == 0 && read_i8(p + match_player::GOALS) == 3 {
            covered!("shot three goals");
            na(call, if read_i8(p + match_player::DEBUT) != 0 { event::HAT_TRICK_ON_DEBUT_FOR_CLUB } else { event::HAT_TRICK }, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0);
        }
        if modo == 5 || modo == 6 {
            retake_shot_with(c, true, c.l17 != 0, call);
            return;
        }
        if anular(c, call) {
            return;
        }
        if c.l11 == 0 && c.l1b >= 0x14 {
            let code = if c.l1b > 0x28 { 0x1fa1 } else if c.l1b > 0x19 { 0x1fa0 } else { 0x1f9f };
            na(call, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, c.l64 as i8);
        }
        if anular(c, call) {
            return;
        }
        if c.l11 == 0 {
            // the top scorer’s marks
            if read_i8(p + match_player::DEBUT) != 0 && read_i8(p + match_player::GOALS) == 1 {
                let code = if player_highlight(p, event::SCORES_TO_CAP_IMPRESSIVE_DEBUT) != 0 { event::SCORES_TO_CAP_IMPRESSIVE_DEBUT } else { event::SCORED_ON_HIS_DEBUT };
                na(call, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, read_i16(p + match_player::GOAL_COUNTS) as i8);
            } else {
                let (g3d, g3f, g41, g43, g45) = (read_i16(p + match_player::GOAL_COUNTS), read_i16(p + match_player::GOAL_COUNTS + 2), read_i16(p + match_player::GOAL_COUNTS + 4), read_i16(p + match_player::GOAL_COUNTS + 6), read_i16(p + match_player::GOAL_COUNTS + 8));
                let redondo = |v: i16| v == 0x32 || (v >= 100 && v % 100 == 0);
                let mark = if g3d == 1 {
                    Some((0x200f, 1))
                } else if g3f == 1 {
                    Some((0x200b, 1))
                } else if g43 == 1 {
                    Some((0x2012, 1))
                } else if g3f >= 10 && g3f % 10 == 0 {
                    Some((0x200b, g3f))
                } else if redondo(g3d) {
                    Some((0x200a, g3d))
                } else if g41 != g3d && redondo(g41) {
                    Some((0x200c, g41))
                } else if g43 != g41 && g43 >= 100 && g43 % 100 == 0 {
                    Some((0x200d, g43))
                } else if g45 == 1 || (g45 >= 5 && g45 % 5 == 0) {
                    Some((0x200e, g45))
                } else {
                    None
                };
                if let Some((code, v)) = mark {
                    covered!("shot top scorer mark");
                    na(call, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, v as i8);
                }
            }
            narrate_first_highlight(call, m, p, lp, &GOAL_HIGHLIGHTS);
        }
        if anular(c, call) {
            return;
        }
        if read_i8(m + engine::GOALKEEPER_DRIBBLED) == 0 && tg() == 1 && c.l20 != 0 {
            na(call, event::GOALIE_OUT_OF_POSITION, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , c.l20 as i8);
        }
        if anular(c, call) {
            return;
        }
        // the goal stands (0x70847e): the comeback and the moments
        c.l12 = c.l12.wrapping_add(1);
        let tarde = (0x55..0x5a).contains(&(minute as i16)) || minute as i16 >= 0x73;
        let campeonato = read_i16(m + engine::PERIOD_END) == 0x3de;
        let dif = c.l12 as i32 - c.l13 as i32;
        let to_the_side = |factor: u32| apply_to_side(m, (lado == 0) as i8, f32::from_bits(factor));
        if read_i8(m + engine::GOLDEN_GOAL_SCORED) != 0 {
            nb(call, event::GOLDEN_GOAL, 0);
            break 'final_;
        }
        if c.l4f == 0 {
            if dif == 2 && ((minute >= 0x46 && campeonato) || minute >= 0x6a) {
                nb(call, event::CLINCHING_GOAL, 0);
                to_the_side(0x3fc66666);
                break 'final_;
            }
            if (dif == 1 || c.l26 != 0) && ((minute >= 0x50 && campeonato) || minute >= 0x6e) {
                nb(call, event::WINNING_GOAL, 0);
                to_the_side(0x3fb9999a);
                break 'final_;
            }
            if c.l12 == c.l13 && c.l26 == 0 && minute >= 0x46 && c.l4e == 0 {
                covered!("shot equaliser at the end");
                let a0 = count_active(m, (lado == 0) as i8) as i8;
                let a1 = count_active(m, lado) as i8;
                let bl: i8 = if a1 < a0 { read_i8(m + (4 + lado as isize as usize)) } else { -1 };
                let (code, factor) = match (bl == -1, tarde) {
                    (true, true) => (0x1fd8, 0x3fb9999a),
                    (true, false) => (0x1fd6, 0x3faccccd),
                    (false, true) => (0x1fd9, 0x3fd33333),
                    (false, false) => (0x1fd7, 0x3fb33333),
                };
                to_the_side(factor);
                nb(call, code, bl);
                break 'final_;
            }
            if dif < 0 && dif > -3 && (minute >= 0x50 || (minute >= 0x46 && c.l12 == 1) || (minute >= 0x3c && c.l12 == 1 && 1 - c.l13 as i32 == -2)) {
                nb(call, if tarde { event::PULLED_ONE_BACK_LATE } else { event::PULLED_ONE_BACK }, 0);
                break 'final_;
            }
        }
        if c.l26 != 0 && minute < 0x50 {
            nb(call, event::LEAD_ON_AWAY_GOALS, 0);
            to_the_side(0x3fb9999a);
        }
    }
    // 0x708844: the play called still disallows
    if side_of_move(m) as i8 > -1 {
        disallowed_goal_with(c, call);
        return;
    }
    if c.l14 != 0 && c.l20 == 0 && tg() == 1 {
        na(call, event::KEEPER_ROOTED_TO_HIS_SPOT, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0);
    }
    if modo == 1 {
        covered!("shot valid goal");
        apply_to_team(m, p, f32::from_bits(0x3ca3d70a));
        add_disposition(m, lado, 0x96);
        add_disposition(m, (lado == 0) as i8, -0x87);
        let k = m + engine::SCORE + (lado as isize * 0x36) as usize;
        write_u8(k + 0, read_u8(k + 0).wrapping_add(1));
        // the score commentary (0x6d4b70 stays in the original)
        let zero = (lado == 0) as u32;
        let mut l3c = 0u32;
        for (code, lado_c, com) in [
            (0x21a3, lp, false),
            (0x21a4, lp, false),
            (0x21a5, lp, false),
            (0x21a6, zero, false),
            (0x21a7, zero, false),
            (0x21a8, zero, false),
            (0x21a9, zero, false),
            (0x21aa, lp, false),
            (0x21ab, lp, true),
            (0x21ac, zero, true),
            (0x21ad, lp, true),
            (0x21ae, zero, true),
            (0x21af, zero, true),
        ] {
            if exe::cm3_match_engine_is_context_commentary_allowed(m, lado_c, code, if com { &mut l3c } else { core::ptr::null_mut() }) != 0 {
                narrate_packed7(call, m, code, 0xff, lado_c, 0xff, 0xff, if com { l3c as i8 } else { 0 });
                break;
            }
        }
        let club_8 = || {
            let t = read_usize(m + engine::MATCH);
            let club = Club(read_usize(t + (if lado != 0 { 0x20 } else { 0x1c })));
            let k = club.nation().addr();
            k != 0 && read_i8(k + nation::FIRST_LANGUAGE) == 8
        };
        let r = random(5);
        let mut done = false;
        if c.l12 as i32 - c.l13 as i32 > r + 2 && random(2) == 0 && club_8() {
            nb(call, event::SILENT_OUTCLASSED, 0);
            done = true;
        }
        if !done && (c.l12 == c.l13 || c.l12 as i32 - 1 == c.l13 as i32 || c.l26 != 0) {
            let x = random(minute);
            if x > random(0x32) && club_8() {
                nb(call, event::SILENT_YOUR_NOT_SINGING, 0);
            }
        }
    }
    write_u8(m + engine::POSSESSION_SIDE, (lado == 0) as u8);
    write_u32(m + engine::BALL_HOLDER, 0);
    write_u8(m + engine::RESTART_TYPE, 8);
    write_u8(m + engine::KICKOFF_ANNOUNCED, 0);
}

/// The shot that missed (part of `shoot`): blocked for a corner, hit the post (ball loose) or wide (goal kick), with
/// commentary by class and context.
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn shot_off_target_with(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let modo = c.mode;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a7: i8| narrate_packed7(call, m, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0xff, 0xff, a7);
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    if c.l11 == 2 {
        // the shot hit someone and went out (0x7040d6): corner
        covered!("shot blocked for corner");
        if c.l28 == 5 {
            na(call, event::SHOT_MISSED_TWO_HEADER, 5);
        } else {
            na(call, event::SHOT_MISSED_TWO, c.l28);
        }
        if modo == 4 || modo == 3 {
            na(call, event::MISSED_IN_SHOOTOUT, 0);
        } else if c.kind == 0x33 && modo == 1 {
            na(call, event::MISSED_PENALTY, 0);
        }
        if modo == 5 || modo == 6 {
            match lado {
                1 => *((m + engine::BALL_Y) as *mut u8) = 0xff,
                0 => *((m + engine::BALL_Y) as *mut u8) = 0xc,
                _ => {}
            }
            retake_shot_with(c, false, false, call);
            return;
        }
        corner_from_shot(c, call);
        return;
    }
    if modo == 4 || modo == 3 {
        na(call, event::MISSED_IN_SHOOTOUT, 0);
        if modo == 4 {
            na(call, event::SILENT_MISSED_IN_35_YARD_SHOOTOUT, 0);
        }
    } else if c.kind == 0x33 {
        na(call, event::MISSED_PENALTY, 0);
    }
    let goalkeeper = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| {
        if c.kind != 0x33 && c.kind != 0x3a && c.l14 == 0 && random(0x32) == 0 && c.l20 == 0 && tg() == 1 {
            narrate_packed7(call, m, if c.kind == 0x1a { event::GOALIE_CHIP_FAILED_SAVE } else { event::KEEPER_DIVES_TO_NO_AVAIL }, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0xff, 0xff, 0);
        }
    };
    if c.kind == 0x33 {
        match c.l10 {
            2 | 5 | 8 | 3 | 4 | 6 | 7 | 9 => {
                na(call, if matches!(c.l10, 2 | 5 | 8) { event::PENALTY_HIT_WIDE } else { event::PENALTY_HIT_OVER }, c.l28);
                narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
            }
            0xa | 0xc => na(call, event::PENALTY_HITS_POST, c.l28),
            0xb | 0xd => na(call, event::PENALTY_HITS_BAR, c.l28),
            _ => {}
        }
    } else {
        match c.l10 {
            2 => {
                na(call, event::SHOT_WELL_WIDE, 0);
                narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
            }
            3 => {
                if c.l28 == 5 {
                    na(call, event::SHOT_WELL_OVER_HEADER, 5);
                } else {
                    na(call, event::SHOT_WELL_OVER, c.l28);
                }
                narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
            }
            4 => {
                na(call, event::SHOT_WELL_OVER_WIDE, 0);
                narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
            }
            5 => na(call, event::SHOT_WIDE, 0),
            6 => na(call, event::SHOT_OVER, 0),
            7 => na(call, event::SHOT_OVER_WIDE, 0),
            8..=0xd => {
                goalkeeper(call);
                na(call, event::SHOT_JUST_WIDE + (c.l10 as u32 - 8), 0);
            }
            _ => {}
        }
    }
    if modo != 1 && modo != 2 {
        if modo == 5 || modo == 6 {
            retake_shot_with(c, false, false, call);
        }
        return;
    }
    match c.l10 {
        0xc | 0xd => {
            // off the post (0x704b27): the ball ricochets
            covered!("shot hits the post");
            if c.l18 {
                if c.l11 == 0 {
                    na(call, event::GREAT_GOAL_DENIED, 0);
                }
            } else if c.l11 == 0 && c.l1b >= 0x19 && read_i16(p + match_player::SHOT_QUALITY) < 0x32 {
                na(call, event::SHOT_DISTANCE_UNLUCKY, c.l64 as i8);
            }
            if c.l14 != 0 && c.l20 == 0 && tg() == 1 {
                narrate_packed7(call, m, event::KEEPER_ROOTED_TO_HIS_SPOT, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0xff, 0xff, 0);
            }
            let l = if c.l11 != 0 { (lado == 0) as u32 } else { lp };
            call(FN_CM3_MATCH_ENGINE_MOVE_BALL_TO_CELL, m, [(read_u8(m + engine::BALL_X) as u32), (read_u8(m + engine::BALL_Y) as u32), 2 | l << 8, 1 | ((c.kind == 0x33) as u32) << 8, 0]);
            if tg() == 1 {
                write_u8(g + match_player::BUSY, read_u8(g + match_player::BUSY).wrapping_add(random(3) as u8));
            }
            write_u8(m + engine::SHOT_REBOUND, 1);
        }
        2..=4 => {
            covered!("shot weak and wide");
            if c.kind != 0x33 {
                narrate_weak_miss_with(c, call);
            }
            for code in [0x21a1, 0x21a2] {
                if player_highlight(p, code) != 0 {
                    na(call, code, 0);
                }
            }
            goal_kick_from_shot(c, call);
        }
        _ => {
            covered!("shot wide");
            if c.kind != 0x33 {
                narrate_miss_with(c, call);
            }
            goal_kick_from_shot(c, call);
        }
    }
}

/// Ball out over the goal line after a shot: puts the ball on the other line and calls ball-out (`exe::cm3_match_engine_ball_out_of_play`).
pub(crate) unsafe fn goal_kick_from_shot(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let m = Engine(c.m);
    match c.side {
        1 => *((m.addr() + engine::BALL_Y) as *mut u8) = 0xff,
        0 => *((m.addr() + engine::BALL_Y) as *mut u8) = 0xc,
        _ => {}
    }
    call(FN_CM3_MATCH_ENGINE_BALL_OUT_OF_PLAY, m.addr(), [c.side as u8 as u32, 0, 0, 0, 0]);
}

/// Commentary for a weak shot wide (classes 2 to 4, 0x704c6d..0x705cb2).
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn narrate_weak_miss_with(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, lado) = (c.p, c.m, c.side);
    let lp = lado as u8 as u32;
    let zero = (lado == 0) as u32;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a7: i8| narrate_packed7(call, m, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0xff, 0xff, a7);
    let n_21c6 = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, r: MatchPlayer| narrate_packed7(call, m, event::UNABLE_TO_SHAKE_MARKER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, r.commentary_id() as u32 , (r.side() as u8) as u32 , 0);
    let reiniciar = || write_u32(c.list + llist::CURSOR, read_u32(c.list + 2));
    if c.l18 && c.l11 == 0 {
        let q = MatchPlayer(free_teammate(m, p));
        if !q.is_null() && read_i8(read_usize(p + match_player::PLAYER) + player_sheet::TEAMWORK) < 10 && {
            let r = random(6);
            read_i8(read_usize(p + match_player::STAFF) + staff::PROFESSIONALISM) < (r as u8).wrapping_add(10) as i8
        } && q.staff().professionalism() < 10
            && random(q.staff().professionalism() as i32) == 0
        {
            covered!("shot teammate free");
            narrate_packed7(call, m, event::SELFISH_PLAYER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, q.commentary_id() as u32 , (q.side() as u8) as u32 , 0);
        } else {
            na(call, event::SOLO_GOAL_MISSED, 0);
        }
        return;
    }
    if (read_i32(m + engine::MOMENTUM_A) as f64) > read_f64(rdata::F64_1680) {
        if c.l40 >= -0x87 {
            if c.kind == 0x3a && c.count == 0 {
                na(call, event::SHOOTING_PLAYER_UNDER_NO_PRESSURE, 0);
            }
        } else if c.kind != 0x3a {
            let n = c.count as i32;
            if random(n * n + 4) != 0 {
                if n == 1 {
                    reiniciar();
                    let r1 = next_list_item(c.list) as usize;
                    if c.l25 != 0 {
                        if is_assist_against_marker(c, r1) {
                            n_21c6(call, MatchPlayer(r1));
                        }
                    } else {
                        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_ONE_PLAYER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, 0);
                    }
                    narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R);
                } else if n == 2 {
                    if random(2) == 0 {
                        na(call, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE, 0);
                    } else {
                        reiniciar();
                        let r1 = next_list_item(c.list) as usize;
                        let r2 = next_list_item(c.list) as usize;
                        if c.l25 != 0 {
                            if r2 != 0 && is_assist_against_marker(c, r2) {
                                n_21c6(call, MatchPlayer(r2));
                            }
                        } else {
                            narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_TWO_PLAYERS, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, read_u8(r2 + match_player::COMMENTARY_ID) as u32 , zero, 0);
                        }
                        if !narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R) {
                            narrate_first_highlight(call, m, r2, zero, &HIGHLIGHTS_R);
                        }
                    }
                } else {
                    na(call, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE, 0);
                }
            }
        }
        na(call, event::GREAT_GOAL_MISSED, 0);
        return;
    }
    let x39 = read_i16(p + match_player::SHOT_QUALITY);
    if x39 > 0x15e {
        if read_i8(p + match_player::GOALS) == 2 && (read_i16(m + engine::CLOCK) as i32 / 11) > 0x32 {
            na(call, event::MISSED_HAT_TRICK_EASY_CHANCE, 2);
        } else {
            na(call, event::MISSED_EASY_CHANCE_NOT_CLOSE, read_i8(p + match_player::GOALS));
            narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
        }
        return;
    }
    if x39 > 0xfa {
        na(call, event::MISSED_EASY_CHANCE_NOT_CLOSE, read_i8(p + match_player::GOALS));
        if !narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P) && c.l25 != 0 {
            reiniciar();
            let r1 = next_list_item(c.list) as usize;
            if is_assist_against_marker(c, r1) {
                n_21c6(call, MatchPlayer(r1));
            }
        }
        return;
    }
    if c.l40 >= -0x87 || c.kind == 0x3a {
        return;
    }
    let n = c.count as i32;
    if random(n * n + 4) == 0 {
        return;
    }
    if n == 1 {
        reiniciar();
        let r1 = next_list_item(c.list) as usize;
        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_ONE_PLAYER, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, 0);
        if !narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R) && c.l25 != 0 && is_assist_against_marker(c, r1) {
            n_21c6(call, MatchPlayer(r1));
        }
    } else if n == 2 && random(2) != 0 {
        reiniciar();
        let r1 = next_list_item(c.list) as usize;
        let r2 = next_list_item(c.list) as usize;
        narrate_packed7(call, m, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE_FROM_TWO_PLAYERS, read_u8(r1 + match_player::COMMENTARY_ID) as u32 , zero, read_u8(r2 + match_player::COMMENTARY_ID) as u32 , zero, 0);
        if !narrate_first_highlight(call, m, r1, zero, &HIGHLIGHTS_R) {
            narrate_first_highlight(call, m, r2, zero, &HIGHLIGHTS_R);
        }
    } else {
        na(call, event::SHOOTING_PLAYER_WAS_UNDER_PRESSURE, 0);
    }
}

/// Commentary for a shot wide (classes 5 to 0xb, 0x705d52..0x706c5c).
pub(crate) unsafe fn narrate_miss_with(c: &ShotLocals, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let (p, m, g, lado) = (c.p, c.m, c.g, c.side);
    let lp = lado as u8 as u32;
    let na = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32, a7: i8| narrate_packed7(call, m, code, read_u8(p + match_player::COMMENTARY_ID) as u32 , lp, 0xff, 0xff, a7);
    let tg = || if read_usize(g + match_player::ENGINE) != 0 { table_a(read_usize(g + match_player::ENGINE), g) } else { 0 };
    let companheiros = |call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| {
        if c.l40 < -0x87 && c.kind != 0x3a {
            narrate_pressure_teammates_with(c, 4, call);
        }
    };
    if c.l18 && c.l11 == 0 {
        na(call, event::SOLO_GOAL_MISSED, 0);
        companheiros(call);
        return;
    }
    if (read_i32(m + engine::MOMENTUM_A) as f64) > read_f64(rdata::F64_1680) {
        companheiros(call);
        na(call, event::GREAT_GOAL_MISSED, 0);
        return;
    }
    let x39 = read_i16(p + match_player::SHOT_QUALITY);
    let k3a = c.kind == 0x3a;
    if (x39 > 0x15e && !k3a) || (x39 > 0xaf && k3a) {
        na(call, if read_i8(p + match_player::GOALS) != 2 { event::MISSED_EASY_CHANCE_CLOSE } else { event::MISSED_HAT_TRICK_EASY_CHANCE }, read_i8(p + match_player::GOALS));
        narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
        return;
    }
    if x39 > 0xfa || k3a {
        na(call, event::MISSED_EASY_CHANCE_CLOSE, read_i8(p + match_player::GOALS));
        narrate_first_highlight(call, m, p, lp, &HIGHLIGHTS_P);
        return;
    }
    if c.l14 != 0 && c.l20 == 0 && tg() == 1 && !matches!(c.l10, 5 | 6 | 7) {
        narrate_packed7(call, m, event::KEEPER_ROOTED_TO_HIS_SPOT, read_u8(g + match_player::COMMENTARY_ID) as u32 , read_u8(g + match_player::SIDE) as u32 , 0xff, 0xff, 0);
    }
    companheiros(call);
}

/// Rust-mode dispatch of the shot's recorded calls to the game (interception, ball deflection, re-shoot, move),
/// unpacking the packed arguments.
pub(crate) unsafe fn dispatch_shot_call(routine: usize, this: usize, a: [u32; 5]) -> u32 {
    match routine {
        0x6cc540 => {
            let f: unsafe extern "thiscall" fn(usize, i8, i8, u32, i8, u32, u32) -> u8 = core::mem::transmute(routine);
            f(this, a[0] as u8 as i8, (a[0] >> 8) as u8 as i8, a[1], a[2] as u8 as i8, a[3], a[4]) as u32
        }
        0x6cd770 => {
            let f: unsafe extern "thiscall" fn(usize, i8, i8, i8, i8, u8, u8, usize) = core::mem::transmute(routine);
            f(this, a[0] as i8, a[1] as i8, a[2] as u8 as i8, (a[2] >> 8) as u8 as i8, a[3] as u8, ((a[3] >> 8) as u8 == 0) as u8, a[4] as usize);
            0
        }
        0x702050 => {
            let f: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, u32) = core::mem::transmute(routine);
            f(this, a[0], a[1], a[2], a[3], 0, 0);
            0
        }
        0x6f46b0 => {
            let f: unsafe extern "thiscall" fn(usize, u32, u32) = core::mem::transmute(routine);
            f(this, a[0], a[1]);
            0
        }
        _ => dispatch_move_calls(routine, this, a),
    }
}

/// Comparer for shoot (`shoot`): runs the original and the Rust copy against the call tape over the engine and both
/// clubs' regions and records any difference.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn compare_shoot_tape(p: MatchPlayer, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32) {
    use std::sync::atomic::Ordering::Relaxed;
    let o = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32, u32)>(IDX_SHOOT);
    let m = p.engine();
    let mut reg = crate::rng::STATE_REGIONS.to_vec();
    reg.extend([(m.addr(), ENGINE_SIZE), (G_MOUSE_LEFT_BUTTON_DOWN, 4), (G_CONTRACT_LOOKUP_RESULT, 4)]);
    if a6 != 0 {
        // the teammates list: the cursor (+0xa) moves
        reg.push((a6 as usize, 14));
    }
    let t = Fixture(m.r#match());
    for club in [t.home_club(), t.away_club()] {
        reg.extend(club_rows(club.addr()));
    }
    let write = RECORD_716.swap(true, Relaxed);
    let a7 = RECORD_A7.swap(true, Relaxed);
    let (_, _, igual, sequencia, k) = compare_com_fita(
        reg,
        || {
            o(p.addr(), a1, a2, a3, a4, a5, a6);
            0
        },
        |chamar| {
            shoot_with(p.addr(), a1, a2, a3, a4, a5, a6 as usize, &mut |rotina, this, args| match rotina {
                // the interception runs inside (its comparer does not write a unit): the plays are the units
                0x6cc540 => {
                    let mut play = |q: usize, a: [u32; 4]| chamar(FN_MATCH_PLAYER_TRY_BLOCK_SHOT, q, [a[0], a[1], a[2], a[3], 0], [u32::MAX, u32::MAX, 0xff, u32::MAX, 0]) as u8;
                    find_interception_with(Engine(this), args[0] as u8 as i8, (args[0] >> 8) as u8 as i8, args[1], args[2] as u8 as i8, args[3], args[4], &mut |side, group, v, a3, a5, a6| {
                        try_side_block_with(Engine(this), side, group, v, a3, 1, a5, a6, &mut play)
                    }) as u32
                }
                _ => {
                    let mask = match rotina {
                        0x6d6f70 => [0xff_ffff, u32::MAX, 0xff, 0xff, 0xff],
                        0x6cd770 => [0xff, 0xff, 0xffff, 0xff, u32::MAX],
                        0x702050 => [0xff, u32::MAX, 0xffff, 0xff, 0],
                        0x6f46b0 => [0xff, 0xff, 0, 0, 0],
                        0x6cd490 => [0xff, 0, 0, 0, 0],
                        0x62ed70 => [u32::MAX, 0, 0, 0, 0],
                        0x6d0980 => [0xff, 0xff, u32::MAX, u32::MAX, 0],
                        0x897760 => [u32::MAX, 0xff, u32::MAX, 0, 0],
                        0x68d0d0 => [0, u32::MAX, 0, 0, 0],
                        0x6e1aa0 | 0x716c90 | 0x6f0630 | 0x714d40 | 0x7103e0 => [0, 0, 0, 0, 0],
                        _ => [0xff, 0, 0, 0, 0],
                    };
                    chamar(rotina, this, args, mask)
                }
            });
            0
        },
    );
    RECORD_A7.store(a7, Relaxed);
    RECORD_716.store(write, Relaxed);
    SCOREBOARD.record(igual && sequencia, || format!("shoot(kind {:#x}, mode {}) {} chamadas: {}", a1 as u8, a4 as u8, k, tape_detail()));
}

/// the engine constructor (the player, tactics and tactical line vectors through the runtime vector constructor
/// `exe::crt_vector_constructor_iterator`; the referee strictness `construct_referee`; the empty list)
/// Original: `build_engine` (0x6b7e50, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn build_engine(m: usize) -> usize {
    let m = Engine(m);
    exe::crt_vector_constructor_iterator(m.addr() + engine::PLAYERS, 0x1be, 0x28, 0x6eada0, 0x6ebd60);
    exe::crt_vector_constructor_iterator(m.addr() + engine::MATCH_MANAGERS, 0xd0, 2, 0x5961c0, 0x6dbb10);
    exe::crt_vector_constructor_iterator(m.addr() + engine::TACTICS, 0x18e3, 2, 0x5b27c0, 0x5a53c0);
    exe::crt_vector_constructor_iterator(m.addr() + engine::TACTICS_BACKUP, 0x18e3, 2, 0x5b27c0, 0x5a53c0);
    exe::new_match_official(m.addr() + engine::REFEREE);
    m.set_event_list(0);
    m.addr()
}

/// the destructor (its own commentator, the list, the strictness and the vectors)
/// Original: `destroy_engine` (0x6b97a0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn destroy_engine(m: usize) {
    let m = Engine(m);
    let destroy: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_SHARED_NOOP_RET0_5A8F60);
    let narr = m.commentator();
    if m.owns_commentator() != 0 && narr != 0 {
        destroy(narr);
        exe::crt_operator_delete(narr);
        m.set_commentator(0);
        m.set_owns_commentator(0);
    }
    let list = m.event_list();
    if list != 0 {
        exe::drop_llist(list);
        exe::crt_operator_delete(list);
        m.set_event_list(0);
    }
    destroy(m.addr() + engine::REFEREE);
    exe::crt_vector_destructor_iterator(m.addr() + engine::TACTICS_BACKUP, 0x18e3, 2, 0x5a53c0);
    exe::crt_vector_destructor_iterator(m.addr() + engine::TACTICS, 0x18e3, 2, 0x5a53c0);
    exe::crt_vector_destructor_iterator(m.addr() + engine::MATCH_MANAGERS, 0xd0, 2, 0x6dbb10);
    exe::crt_vector_destructor_iterator(m.addr() + engine::PLAYERS, 0x1be, 0x28, 0x6ebd60);
}

/// Angle in degrees (0..359) of cell (i, j) seen from the centre, for the global table 0xb67c30 used by ball
/// deflection.
pub(crate) unsafe fn cell_angle_degrees(i: i32, j: i32) -> u16 {
    let graus = read_f64(rdata::F64_57_29577951);
    let mut a: i32 = if i == 0 {
        if j > 0 {
            0
        } else if j < 0 {
            0xb4
        } else {
            return 0;
        }
    } else if i > 0 && j == 0 {
        0x5a
    } else if i < 0 && j == 0 {
        0x10e
    } else if i > 0 {
        if j > 0 {
            ftol((i as f64 / j as f64).abs().atan() * graus)
        } else {
            ftol((j as f64 / i as f64).abs().atan() * graus + read_f64(rdata::F64_90))
        }
    } else if j < 0 {
        ftol((i as f64 / j as f64).abs().atan() * graus + read_f64(rdata::F64_180))
    } else {
        ftol((j as f64 / i as f64).abs().atan() * graus + read_f64(rdata::F64_270))
    };
    if a as i16 > 0x167 {
        a = 0;
    } else if (a as i16) < 0 {
        a += 0x168;
    }
    a as u16
}

/// Builds the 0x19-byte pre-match event (record, club, flags, starter, side, code) and appends it to the engine's event
/// list (`engine::EVENT_LIST`, LLIST::add_tail).
pub(crate) unsafe fn push_prematch_event(m: Engine, sheet: Staff, club: Club, bandeiras: u32, starter: u8, side: u8, code: u16) {
    let mut ev = [0u8; 0x19];
    ev[0..4].copy_from_slice(&*(sheet.addr() as *const [u8; 4]));
    ev[4..8].copy_from_slice(&*(club.addr() as *const [u8; 4]));
    ev[8..0xc].copy_from_slice(&bandeiras.to_le_bytes());
    ev[0xc] = starter;
    ev[0xd] = side;
    ev[0xe] = 0;
    ev[0xf..0x13].copy_from_slice(&u32::MAX.to_le_bytes());
    ev[0x13..0x15].copy_from_slice(&code.to_le_bytes());
    ev[0x15..0x19].copy_from_slice(&u32::MAX.to_le_bytes());
    exe::llist_add_tail(m.event_list(), ev.as_ptr() as usize, 0x19);
}

/// `0x6b7f20` (ret 0x10, match_eng.cpp, 6 KB): prepares match `jogo` in the engine; returns 0 if the match had already
/// ended.
///
/// It zeroes the state, the weather (`engine::WEATHER`: `get_match_weather`, `get_pitch_condition`, `check_postponement` in the original routine), the kits
/// (0x6d47e0), the referee (0x6e9470) and the pitch conditions (`calculate_match_attendance`, `engine::PITCH_CONDITION`), both squads (`select_side`, with the
/// error box below 11), the commentator (given or new, `construct_commentary_queue`), the strength of the sides and the marking.
///
/// The pre-match event list (`exe::new_llist`) receives the players unhappy with their contract (0x13), another club's interest
/// (0x1e), form (5, 4) and contract expiry (6).
///
/// Without `rapida`, it draws who kicks off (`engine::NEXT_KICKOFF_SIDE`/`engine::POSSESSION_SIDE`) and set piece 8. Returns 0 if the match had already ended
/// (+0x8eba).
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn prepare_match_with(m: usize, game: usize, fast: u8, commentator: usize, ao_vivo: u8) -> u8 {
    let clear = |of: usize, ate: usize| core::ptr::write_bytes((m + of) as *mut u8, 0, ate - of);
    write_usize(m + engine::MATCH, game);
    write_u8(m + engine::SHOOTOUT_STATE, 0);
    write_u8(m + engine::PUNISHMENT_STATE, 0);
    clear(engine::HIGHLIGHTS_GIVEN, 0x21e + 8000);
    write_u8(m + engine::MATCH_RUNNING, 0);
    write_u8(m + engine::PENDING_INCIDENT_COUNT, 0);
    write_u8(m + engine::SIDE_SENT_OFF + 1, 0);
    write_u8(m + engine::SIDE_SENT_OFF, 0);
    write_u16(m + engine::SIDE_REPUTATION, read_u16(read_usize(game + fixture::HOME_CLUB) + club::REPUTATION));
    write_u16(m + engine::SIDE_REPUTATION + 2, read_u16(read_usize(game + fixture::AWAY_CLUB) + club::REPUTATION));
    write_u8(m + engine::SIDE_OUT_OF_POSITION, 0);
    write_u8(m + engine::SIDE_OUT_OF_POSITION + 1, 0);
    write_u32(m + engine::FURTHEST_FORWARD, 0);
    write_u32(m + engine::FURTHEST_FORWARD_SIDE1, 0);
    write_u16(m + engine::LAST_SHOT_MINUTE, 0xffff);
    write_u8(m + engine::LAST_SHOT_SIDE, 0);
    write_u16(m + engine::PASS_TYPE, 0xffff);
    let team = (game + fixture::SQUAD_RULES) as *mut u16;
    if read_u8(game + fixture::SQUAD_RULES) & 0xf > 9 {
        *team = (*team & 0xfff9) | 9;
    }
    if (read_u8(game + fixture::SQUAD_RULES) & 0xf0) as u32 > 0x90 {
        *team = (*team & 0xff9f) | 0x90;
    }
    let clima = read_usize(G_WEATHER);
    exe::weather_get_match_weather(clima, m + engine::WEATHER, game);
    write_u8(m + 1, exe::weather_get_pitch_condition(clima, m + engine::WEATHER, game));
    let v = exe::weather_check_postponement(clima, game);
    *team = ((((v & 3) as i8 as i16) << 12) as u16) | (*team & 0xcfff);
    if *team & 0x2000 == 0 {
        *team &= 0xcfff;
        write_u8(m + engine::ABANDON_MINUTE, 0xff);
    } else {
        write_u8(m + engine::ABANDON_MINUTE, if random(2) != 0 { (random(0x19) as u8).wrapping_add(0xf) } else { (random(0x1e) as u8).wrapping_add(0x32) });
        if matches!(read_u8(m + 1), 0 | 2 | 4) {
            *team &= 0xcfff;
            write_u8(m + engine::ABANDON_MINUTE, 0xff);
        }
    }
    write_u32(m + engine::FORMATION_TABLE, (m + engine::FORMATION_TABLE_DATA) as u32);
    write_u32(m + engine::FORMATION_TABLE_SIDE1, (m + engine::FORMATION_TABLE_DATA_SIDE1) as u32);
    write_u32(m + engine::POSITION_TABLE, (m + engine::POSITION_TABLE_DATA) as u32);
    write_u32(m + engine::POSITION_TABLE_SIDE1, (m + engine::POSITION_TABLE_DATA_SIDE1) as u32);
    write_u32(m + engine::ARROW_TABLE, (m + engine::ARROW_TABLE_DATA) as u32);
    write_u32(m + engine::ARROW_TABLE_SIDE1, (m + engine::ARROW_TABLE_DATA_SIDE1) as u32);
    if read_u8(G_MATCH_ZONE_TABLE_INIT_PENDING) != 0 {
        for i in -8..9i32 {
            for j in -11..12i32 {
                write_u16(0xb67c30 + ((i * 24 + j) * 2) as isize as usize, cell_angle_degrees(i, j));
            }
        }
        write_u8(G_MATCH_ZONE_TABLE_INIT_PENDING, 0);
    }
    write_u16(m + engine::INJURY_COUNT, 0);
    write_u8(m + engine::MATCH_ALREADY_OVER, 0);
    write_u16(m + engine::CLOCK, 0);
    write_u8(m + engine::STOPPAGE_TIME, 0);
    write_u8(m + engine::SUBSTITUTION_PENDING, 0);
    write_u16(m + engine::PERIOD_END, 0x1ef);
    write_u16(m + engine::SUB_TICK, 0);
    write_u8(m + engine::GOLDEN_GOAL_SCORED, 0);
    write_u8(m + engine::SHOOTOUT_SHOTS, 0);
    write_u8(m + engine::SHOOTOUT_SHOTS + 1, 0);
    write_u16(m + engine::LAST_SUBSTITUTION_TICK, 0);
    write_u16(m + engine::LAST_SUBSTITUTION_TICK + 2, 0);
    write_u8(m + 4, 0xb);
    write_u8(m + 5, 0xb);
    write_u16(m + engine::LAST_STANCE_CALL_TICK, 0x2710);
    write_u16(m + engine::LAST_STANCE_CALL_TICK + 2, 0x2710);
    write_u32(m + engine::ADJUSTED_PLAYER_ID, u32::MAX);
    for o in [0x1a4, 0x1cd, 8, 9, 6, 7, 0x1a5, 0x1a6] {
        write_u8(m + o, 0);
    }
    write_u32(m + engine::MOMENTUM_B, 0);
    write_u32(m + engine::MOMENTUM_A, 0);
    write_u8(m + engine::SIDE_STANCE, 0xff);
    write_u8(m + engine::SIDE_STANCE + 1, 0xff);
    write_u32(m + engine::STANCE_FACTOR, 0xc47a0000);
    write_u32(m + engine::STANCE_FACTOR + 4, 0xc47a0000);
    write_u8(m + engine::BALL_TRANSIT_TICKS, 0);
    write_u8(m + engine::TRANSIT_TARGET_X, 0);
    write_u8(m + engine::TRANSIT_TARGET_Y, 0);
    write_u32(m + engine::BALL_RECEIVER, 0);
    write_u8(m + engine::SET_PIECE_KIND, 0);
    write_u8(m + engine::SHOT_PENDING, 0);
    write_u8(m + engine::STOPPAGE_ANNOUNCED, 0);
    write_u8(m + engine::STOPPAGE_ANNOUNCED + 1, 0);
    write_u16(m + engine::PENDING_PLAY_CODE, 0xffff);
    write_u32(m + engine::PENDING_PLAY_OFFENDER, 0);
    write_u32(m + engine::PENDING_PLAY_VICTIM, 0);
    write_u8(m + engine::PENDING_PLAY_SERIOUS, 0);
    write_u8(m + engine::PENDING_PLAY_KIND, 0);
    for o in 0x475b..=0x475e {
        write_u8(m + o, 0xff);
    }
    write_u32(m + engine::FOULED_PLAYER, 0);
    write_u8(m + 2, 0xff);
    write_u8(m + 3, 0xff);
    clear(engine::SIDE0_POSSESSION_HIGH, 0x8f7a);
    clear(engine::BALL_TIME_THIRD_1, 0x21e);
    clear(engine::POSSESSION_WINDOW_LOW, 0xaf);
    clear(engine::SIDE0_POSSESSION_WINDOW_HIGH, 0x8e9b);
    write_u8(m + engine::POSSESSION_WINDOW_INDEX, 0);
    write_u8(m + engine::LAST_POSSESSION_SIDE, 0xff);
    write_u16(m + engine::BALL_DIRECTION, 0xb4);
    write_u8(m + engine::BALL_ROLL, 0);
    write_u32(m + engine::BALL_HOLDER, 0);
    write_u8(m + engine::BALL_HEIGHT, 0);
    for o in [0xf576, 0xf57a, 0xf57e, 0xf5ae, 0x91de, 0xf586, 0xf58a, 0xf5a6, 0xf5aa, 0xf58e, 0xf592] {
        write_u32(m + o, 0);
    }
    clear(engine::GRID, engine::GRID + 0x97e * 4);
    write_u32(m + engine::GOALKEEPER, 0);
    write_u32(m + engine::GOALKEEPER_SIDE1, 0);
    for l in 0..2usize {
        let e = 0xf5bd + 0x36 * l;
        clear(e - 1, e + 0x10);
        clear(e + 0x11, e + 0x35);
        write_u8(m + engine::POSSESSION_COUNTER + l, 0);
    }
    write_u32(m + engine::TEMPO_ROLL_A, 0x40c00000);
    write_u32(m + engine::TEMPO_ROLL_B, 0x40c00000);
    write_u32(m + engine::TEMPO_GOALS_ROLL, 0x40a00000);
    write_u8(m + 0, fast);
    if read_u8(G_MATCH_ENGINE_ENABLED) == 0 {
        write_u8(m + 0, 1);
        write_u8(m + engine::OWNS_COMMENTATOR, 0);
    }
    write_u8(m + engine::LIVE_MATCH, ao_vivo);
    let (home, away) = (read_usize(game + fixture::HOME_CLUB), read_usize(game + fixture::AWAY_CLUB));
    write_u8(m + engine::SIDE_KIT, kit(home, away, 1));
    write_u8(m + engine::SIDE_KIT + 1, kit(away, home, 0));
    let x2e = read_i16(game + fixture::REFEREE);
    let referee = if read_u32(G_OFFICIALS_MANAGER) != 0 && *(game as *const i32) != -2 && x2e > -1 {
        read_u32(G_OFFICIAL_TABLE).wrapping_add((x2e as i32 * 0x2b) as u32) as usize
    } else {
        0
    };
    init_strictness(m + engine::REFEREE, m as u32, referee);
    let comp = read_usize(game + fixture::COMPETITION);
    if read_i32(game) != -2 && *(comp as *const u32) != read_u32(KEY_CLUB_COMP_RESERVE) {
        write_u32(m + engine::ATTENDANCE, if on(Opt::RealAttendance) {
            crate::tweaks::publico::jogo(read_usize(G_STADIUM), game, (m + engine::PITCH_CONDITION) as *mut i32) as u32
        } else {
            exe::stadium_calculate_match_attendance(read_usize(G_STADIUM), game, m + engine::PITCH_CONDITION)
        });
    } else {
        write_u32(m + engine::ATTENDANCE, 0);
        write_u32(m + engine::PITCH_CONDITION, 0);
        write_u32(m + engine::PITCH_CONDITION + 4, 0);
        write_u32(m + engine::PITCH_CONDITION + 8, 0);
    }
    if read_u32(m + engine::PITCH_CONDITION) == 0 {
        write_u32(m + engine::PITCH_CONDITION, 100);
        write_u32(m + engine::PITCH_CONDITION + 4, 0x5a);
        write_u32(m + engine::PITCH_CONDITION + 8, 0xa);
    }
    if read_i32(game) == -2 {
        write_u16(m + engine::SIDE_PITCH_HANDICAP, 0);
    } else {
        // pitch wear (+0x1ad) and how much it weighs (+0x1ae)
        let (g2, g6, ga) = (read_u32(m + engine::PITCH_CONDITION) as i32 as f64, read_u32(m + engine::PITCH_CONDITION + 4) as i32 as f64, read_u32(m + engine::PITCH_CONDITION + 8) as i32 as f64);
        let x = g6 * read_f64(rdata::F64_100) / g2;
        let t = (read_f64(rdata::F64_100) - x) as f32;
        let a = (ga * read_f64(rdata::F64_0_0001) + read_f64(rdata::F64_5)) - x * read_f64(rdata::F64_0_3333333333);
        let a = if !(a > read_f64(rdata::F64_10)) && a < read_f64(rdata::F64_0) { read_f64(rdata::F64_0) } else if a > read_f64(rdata::F64_10) { read_f64(rdata::F64_10) } else { a };
        write_u8(m + engine::SIDE_PITCH_HANDICAP, ftol(a) as u8);
        let stadium = read_usize(home + club::STADIUM);
        let base = if stadium == read_usize(game + fixture::STADIUM) || stadium == read_usize(away + club::STADIUM) { read_f32(rdata::F32_1) } else { read_f32(rdata::F32_0) } as f64;
        let c = (g6 * read_f64(rdata::F64_0_0001) + read_f64(rdata::F64_5)) - t as f64 * read_f64(rdata::F64_0_3333333333);
        let cf = c as f32 as f64;
        let smaller = if c > read_f64(rdata::F64_10) { read_f64(rdata::F64_10) } else { cf };
        let r = if base > smaller { base } else if cf > read_f64(rdata::F64_10) { read_f64(rdata::F64_10) } else { cf };
        write_u8(m + engine::SIDE_PITCH_HANDICAP + 1, ftol(r) as u8);
    }
    // the squads
    let (mut n_casa, mut n_fora) = (0i8, 0i8);
    let pouco = |n: i8, row: u32, text: usize| {
        let format: unsafe extern "C" fn(usize, usize, ...) -> i32 = core::mem::transmute(FN_CRT_SPRINTF);
        let join: unsafe extern "C" fn(*mut u8, *mut u8, u32) -> usize = core::mem::transmute(FN_UTILS_GET_VERSION_STRING);
        let mut data = [0u8; 8];
        let mut quando = [0u8; 200];
        let (mut nome, mut ext) = ([0u8; 256], [0u8; 256]);
        let j = read_usize(m + engine::MATCH);
        exe::new_date((data.as_mut_ptr()) as *mut u8 as usize, read_u16(j + fixture::DAY) as u32, read_u16(j + fixture::YEAR) as u32);
        exe::date_get_short_weekday_date_string(data.as_mut_ptr(), quando.as_mut_ptr(), 200, 0xff);
        let id = read_i32(j);
        let comp = if id == -2 { 0xa158dc } else if id == -1 { 0xa158ec } else { read_usize(j + fixture::COMPETITION) + competition::SHORT_NAME };
        format(0xde1f64, text, n as i32, read_usize(j + fixture::HOME_CLUB) + club::SHORT_NAME, read_usize(j + fixture::AWAY_CLUB) + club::SHORT_NAME, comp, quando.as_ptr());
        exe::crt_strtok(0xa15884, 0, 0, nome.as_mut_ptr(), ext.as_mut_ptr());
        let s = join(nome.as_mut_ptr(), ext.as_mut_ptr(), row);
        format(0xae24d0, 0x9870e8, s, nome.as_ptr(), ext.as_ptr(), row);
        exe::gui_show_message_box(0x9870e0, 0xae24d0, 0);
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    };
    let nc = exe::match_man_init(m + engine::MATCH_MANAGERS, m, read_usize(home + club::MANAGER), home + club::SQUAD, m + engine::PLAYERS, 0, home, away, game, &mut n_casa);
    if nc < 0xb {
        pouco(nc, 0x264, 0xa158b0);
    }
    let nf = exe::match_man_init(m + engine::MATCH_MANAGERS_SIDE1, m, read_usize(away + club::MANAGER), away + club::SQUAD, m + engine::PLAYERS_SIDE1, 1, away, home, game, &mut n_fora);
    if nf < 0xb {
        pouco(nf, 0x28c, 0xa15858);
    }
    if (n_fora as i32 + n_casa as i32) < 5 && ao_vivo == 0 {
        write_u8(m + 0, 1);
    }
    core::ptr::copy_nonoverlapping((m + engine::TACTICS) as *const u8, (m + engine::TACTICS_BACKUP) as *mut u8, 0xc71 * 4 + 2);
    write_u16(m + engine::SIDE_STRENGTH, 0x6e);
    write_u16(m + engine::SIDE_STRENGTH + 2, 0x6e);
    write_u32(m + engine::COMMENTATOR, 0);
    if read_u8(m + engine::MATCH_ALREADY_OVER) != 0 {
        write_u8(m + 0, 1);
        write_u8(m + engine::OWNS_COMMENTATOR, 0);
        return 0;
    }
    // o narrador
    if commentator != 0 {
        write_u32(m + engine::COMMENTATOR, commentator as u32);
        write_u8(m + engine::OWNS_COMMENTATOR, 0);
    } else {
        let new: unsafe extern "C" fn(u32) -> usize = core::mem::transmute(FN_CRT_OPERATOR_NEW);
        let p = new(0x2db1);
        write_u32(m + engine::COMMENTATOR, if p != 0 { exe::new_match_events(p, read_u8(m + engine::LIVE_MATCH)) as u32 } else { 0 });
        write_u8(m + engine::OWNS_COMMENTATOR, 1);
        write_u8(read_u32(m + engine::COMMENTATOR) as usize, 1);
    }
    side_strength(m, 0);
    side_strength(m, 1);
    individual_marking(m);
    write_u8(m + engine::MATCH_RUNNING, 1);
    let slots = read_usize(G_TACTICS);
    let starter = |l: usize, k: i8| Engine(m).player(l as i8, k as usize).addr();
    for (l, o_clube, o_marca, o_destino) in [(0usize, 0x1c, 0x40, 0xf5cd), (1, 0x20, 0x41, 0xf603)] {
        let k = marked_slot(slots, read_usize(game + o_clube), (read_u8(game + o_marca) == 0) as u32, 0);
        write_u8(m + o_destino, if starter(l, k) == 0 {
            0xff
        } else {
            let k = marked_slot(slots, read_usize(game + o_clube), (read_u8(game + o_marca) == 0) as u32, 0);
            read_u8(starter(l, k))
        });
    }
    // the list of pre-match events
    let new: unsafe extern "C" fn(u32) -> usize = core::mem::transmute(FN_CRT_OPERATOR_NEW);
    let p = new(0xe);
    let list = if p != 0 { exe::new_llist(p) } else { 0 };
    write_u32(m + engine::EVENT_LIST, list as u32);
    'eventos: {
        if list == 0 || is_national_team(home) != 0 {
            break 'eventos;
        }
        if read_u8(m + 0) != 0 {
            return 1;
        }
        let comp = read_usize(game + fixture::COMPETITION);
        if read_u8(game + fixture::HOME_SIDE_MARK) == 0 || comp == 0 {
            break 'eventos;
        }
        let amistosos = read_usize(G_FRIENDLY);
        if amistosos != 0 && is_friendly(amistosos, comp) != 0 {
            break 'eventos;
        }
        add_prematch_player_events(Engine(m), Fixture(game));
    }
    if read_u8(m + 0) == 0 {
        if random(2) != 0 {
            write_u8(m + engine::NEXT_KICKOFF_SIDE, 1);
            write_u8(m + engine::POSSESSION_SIDE, 0);
        } else {
            write_u8(m + engine::NEXT_KICKOFF_SIDE, 0);
            write_u8(m + engine::POSSESSION_SIDE, 1);
        }
        write_u8(m + engine::RESTART_TYPE, 8);
        write_u8(m + engine::KICKOFF_ANNOUNCED, 0);
    }
    1
}

/// The pre-match events of each player on the pitch (0x6b8d9b to 0x6b9745).
///
/// The contract (`exe::contract_manager_get_contract_for_club`) and the position marks (`staff_get_natural_position_mask` against `read_1bc`/`exe::match_player_get_secondary_position`) give contract unhappiness (0x13,
/// with points from the player sheet); his reputation against the club's, the other club's interest (0x1e); the form
/// from the average (`get_stat`) and the index of [0xb74350], 5 or 4; the contract ending soon (`exe::date_days_since`), 6.
#[allow(clippy::cognitive_complexity)]
pub(crate) unsafe fn add_prematch_player_events(m: Engine, game: Fixture) {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let slots = read_usize(G_TACTICS);
    let index = || {
        let t = read_usize(G_PLAYER_STATS);
        let d = read_f64(t + player_stats_fields::RATED_COUNT);
        if d == read_f64(rdata::F64_0) { read_f64(rdata::F64_6_8) } else { read_f64(t + player_stats_fields::RATING_SUM) / d }
    };
    for side in 0..2i8 {
        let starter_of_the_slot = |j: usize| {
            let (c, marca) = if side == 0 { (game.home_club(), game.home_side_mark()) } else { (game.away_club(), (game.away_side_mark() as u8)) };
            let k = marked_slot(slots, c.addr(), (marca == 0) as u32, 0);
            (j == m.player(side as i8, k as usize).addr()) as u8
        };
        for k in 0..20usize {
            let j = m.player(side, k).addr();
            if read_i8(j + match_player::POSITION) < 0 {
                continue;
            }
            let f = Staff(read_usize(j + match_player::STAFF));
            let club = Club(if side != 0 { game.away_club().addr() } else { game.home_club().addr() });
            if is_national_team(club.addr()) != 0 || club.nation().addr() == 0 {
                break;
            }
            if f.player().is_null() {
                continue;
            }
            let c = contract_with_club(contracts, f.addr(), club.addr());
            if c == 0 {
                continue;
            }
            let a = exe::staff_get_natural_position_mask(f) as u16;
            let bb = read_1bc(j);
            let d = player_table_b(j);
            let flags = contract_flags(c);
            let marked = flags & 0x40 != 0 || read_u32(c + contract::GRIEVANCES) & 0x2000000 != 0;
            if marked && a != 0 && ((d & a) == d || (bb & a) != bb) {
                covered!("prematch unhappy");
                push_prematch_event(m, f, club, 0, 0, k as u8, 0x13);
            } else if (f.job_for_club() as i8) != 0xc && a != 0 && (d & a) != d && (bb & a) != bb {
                let s: i16 = if a == 1 {
                    6
                } else if (d | 4) != 0 && f.player().defender() < 10 && f.player().defensive_midfielder() < 10 {
                    2
                } else if (d | 4) != 0 && (a | 4) != 0 {
                    -1
                } else if (d | 0x10) != 0 && (a | 0x10) != 0 {
                    0
                } else if (d | 0x40) != 0 && (a | 0x40) != 0 {
                    0
                } else {
                    1
                };
                let w = f.player().current_reputation();
                let f5b = f.professionalism();
                let f57 = f.ambition();
                if w > 0xcb2
                    && (w > 0x1d4c || (w.wrapping_add((f57 as i16).wrapping_add(s.wrapping_mul(20)).wrapping_mul(25))) > club.reputation())
                    && f5b < 0xf
                    && f57 > 5
                    && (f.temperament() as i32 + f5b as i32) < 0x19
                {
                    let mut p: i16 = match s {
                        6 => 0x19,
                        2 => 5,
                        0 => -3,
                        _ => 0,
                    };
                    p += if f5b == 1 { 0x14 } else if f5b < 6 { 0xa } else { 5 };
                    if (a | 4) != 0 {
                        p -= 5;
                    }
                    if f57 == 1 {
                        p -= 3;
                    } else if f57 < 6 {
                        p -= 1;
                    }
                    if w > 0x186a {
                        p += if f57 > 0xf && f5b < 6 { 5 } else { 3 };
                    }
                    let f5a = f.pressure();
                    if f5a > 0xa && (f.age() as i8) < 0x18 && f57 > 0xf {
                        p += 5;
                    }
                    if f5a == 1 {
                        p -= 0xa;
                    } else if f5a < 6 {
                        p -= 5;
                    }
                    if read_u32(c + contract::GRIEVANCES) != 0 {
                        p += 5;
                    } else if contract_flags(c) != 0 {
                        p += 1;
                    } else {
                        p -= 3;
                    }
                    if contract_flags(c) & 0x40 != 0 {
                        p += 5;
                    }
                    if likes_club(f.addr(), club.addr()) != 0 {
                        p -= 3;
                    }
                    if club.manager().addr() != 0 && likes(f.addr(), club.manager().addr()) != 0 {
                        p -= 5;
                    }
                    if p > 5 && (p as i32) > random(0x1e) {
                        covered!("prematch unhappy with position");
                        push_prematch_event(m, f, club, 0x40, 0, k as u8, 0x13);
                    }
                }
            }
            // another club’s interest (0x6b917a)
            let pe = PlayerSheet(read_usize(j + match_player::PLAYER));
            let r = random(7);
            if (pe.leadership() as i32) > r + 6 && pe.current_reputation() > 0xea6 && f.professionalism() < 7 && (f.professionalism() as i32) < random(0xf) {
                let x = random(read_i16(read_usize(j + match_player::PLAYER) + player_sheet::CURRENT_REPUTATION) as i32);
                if random(club.reputation() as i32) < x && *((c + contract::GRIEVANCES) as *const u32) & 0x2f7a0b != 0 {
                    covered!("prematch interest");
                    push_prematch_event(m, f, club, read_u32(c + contract::GRIEVANCES), starter_of_the_slot(j), side as u8, 0x1e);
                }
            }
            // a forma
            let sheet_61 = f.player();
            let mut form = f.age() as i8;
            if !sheet_61.is_null() {
                let x0f = sheet_61.goalkeeper();
                if x0f == 0x14 {
                    form = form.wrapping_sub(2);
                } else if sheet_61.defender() == 0x14 {
                    form = form.wrapping_sub(1);
                } else if sheet_61.attacker() == 0x14 || sheet_61.attacking_midfielder() == 0x14 {
                    form = form.wrapping_add(1);
                }
                let x3c = sheet_61.stamina();
                if x0f != 0x14 && x3c > 0xf {
                    form = form.wrapping_sub(2);
                } else if x3c > 0xa {
                    form = form.wrapping_sub(1);
                } else if x0f != 0x14 && x3c < 6 {
                    form = form.wrapping_add(1);
                }
            }
            let sheet_average = read_usize(G_PLAYER_STATS);
            if form < 0x17 {
                let m1 = exe::playerstats_get_stat(sheet_average, sheet_61, 6, 1, 6.5) as f32;
                let m2 = exe::playerstats_get_stat(sheet_average, f.player().addr(), 6, 0x11, 6.5) as f32;
                let mut al = f.professionalism().wrapping_add(f.pressure()).wrapping_add(f.age() as i8).wrapping_sub(0x1e);
                if al < 4 {
                    al = 4;
                } else if form < 0x12 && al > 0x19 {
                    al = 0x19;
                    let x3c = f.player().stamina();
                    if x3c < 0xa {
                        al = 0x19 - x3c;
                    }
                }
                let f61 = f.player();
                if !f61.is_null()
                    && (f.int_apps() as i8) == 0
                    && f61.current_reputation() < 0x1b58
                    && club.reputation() > 0xcb2
                    && (al as f64) < m1 as f64
                    && game.home_side_mark() != 0
                    && random(al as i32) == 0
                    && (m2 as f64) < index()
                {
                    covered!("prematch form down");
                    push_prematch_event(m, f, club, read_u32(c + contract::GRIEVANCES), starter_of_the_slot(j), side as u8, 5);
                }
            } else if form > 0x20 {
                let m1 = exe::playerstats_get_stat(sheet_average, sheet_61, 6, 1, 6.5) as f32;
                let m2 = exe::playerstats_get_stat(sheet_average, f.player().addr(), 6, 0x11, 6.5);
                if m1 as f64 > read_f32(rdata::F32_2) as f64 {
                    let mut z = m1 as f64 * read_f64(rdata::F64_0_1);
                    if !(z < read_f64(rdata::F64_1)) {
                        z = read_f64(rdata::F64_1);
                    }
                    if m2 < index() - read_f64(rdata::F64_1) + z {
                        covered!("prematch form up");
                        push_prematch_event(m, f, club, read_u32(c + contract::GRIEVANCES), starter_of_the_slot(j), side as u8, 4);
                    }
                }
            }
            // the end of the contract
            if random(f.temperament() as i32) == 0 && f.player().dirtiness() > 0xf {
                let d = exe::date_days_since(G_CURRENT_DATE, f.date_joined_club() as u32 , f.date_joined_club_leap_year() as u32);
                let r = random(200) + 0x32;
                if d > r && form > 0x17 {
                    let g = read_i8(c + contract::MATCHES_LEFT_OUT);
                    if (g as i32) > random(4) + 2 {
                        covered!("prematch end of contract");
                        push_prematch_event(m, f, club, read_u32(c + contract::GRIEVANCES), starter_of_the_slot(j), side as u8, 6);
                    }
                }
            }
        }
    }
}

/// clears the state, the weather (`get_match_weather`/`get_pitch_condition`/`check_postponement`), the kits, the referee, the pitch (`calculate_match_attendance`,
/// +0x1ad/+0x1ae), the squads (`select_side`), the commentator (given or new), the side strength, the marking, the angle
/// table and the pre-match event list (unhappiness 0x13, interest 0x1e, form 5/4, contract end 6); draws who kicks off
/// Original: `prepare_match` (0x6b7f20, match_eng.cpp (6 KB), thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn prepare_match(m: usize, game: usize, fast: u32, commentator: usize, ao_vivo: u32) -> u8 {
    prepare_match_with(m, game, fast as u8, commentator, ao_vivo as u8)
}

// simplification: the creation, the preparation and the end of the engine have no comparison of their own (they allocate the
// commentator and the list, which the tape would have to reproduce); validated by the career (Rust x original),
// like the engine loop. The routines they call are still compared.

/// 0x6cda20 (ret 8, match_eng.cpp) with the calls that touch things outside the engine injected (`redo_team` and `exe::match_man_make_substitutions`
/// of the staff, 0x897760 writes the captain): `j` leaves the pitch (injury or sending-off).
///
/// Without `ja_fora`, adds to +0x23, writes the minute (`engine::CLOCK` / 11, at most the end of the period: 45, 90, 105, 120)
/// in +0x21 and removes him from the grid (`exe::cm3_match_engine_remove_player_from_pitch` with -3). He ends up with +0x19 = -3. In matches with a human
/// manager (the side's `engine::SIDE0_MANAGER`, `exe::human_manager_is_on_holiday`/`exe::human_manager_controls_reserve_team`), it only continues with `engine::SIDE0_MANAGER_TACTIC_SLOT` and outside national teams. With
/// +0x1a3 it stops.
///
/// Goalkeeper (table 1) with the side's `engine::SIDE0_MANAGER_SUBSTITUTIONS_LEFT`: the staff swap the goalkeeper (`exe::match_man_make_substitutions` with 1). Otherwise the staff
/// rebuild the team (`redo_team` and `exe::match_man_make_substitutions` with 0); if he was the captain (`exe::tactics_find_captain_slot`), the best rated (`best_rated`) becomes
/// captain (0x897760); it zeroes the side's position-1 player and recomposes it (`exe::cm3_match_engine_get_goalkeeper`).
///
/// Outside matches with a human manager it stores the substitution minute (`engine::LAST_SUBSTITUTION_TICK` + 2 x side). At the end it rebuilds
/// the side's strength (`exe::cm3_match_engine_recalc_side_score`) and the individual marking (`individual_marking`).
pub(crate) unsafe fn player_left_pitch_with(m: Engine, j: MatchPlayer, ja_away: u8, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let b = |o: usize| (j.addr() + o) as *mut i8;
    if ja_away == 0 {
        *b(match_player::RED_CARDS) = (*b(match_player::RED_CARDS)).wrapping_add(1);
        let min = (m.clock() as i32 / 11) as i8;
        *b(match_player::MINUTE_LEFT_PITCH) = min;
        let ceiling = match m.period_end() {
            0x1ef => Some(0x2d),
            0x3de => Some(0x5a),
            0x483 => Some(0x69),
            0x528 => Some(0x78),
            _ => None,
        };
        if let Some(t) = ceiling {
            *b(match_player::MINUTE_LEFT_PITCH) = min.min(t);
        }
        exe::cm3_match_engine_remove_player_from_pitch(m, j, -3);
    }
    let goalkeeper = exe::match_player_get_position(j) == 1;
    *b(match_player::POSITION) = -3;
    let side = j.side();
    let base = Engine((m.addr() as isize + side as isize * 0xd0) as usize);
    let t = m.r#match();
    let club_of = |l: i8| if l == 0 { *((t + fixture::HOME_CLUB) as *const usize) } else { *((t + fixture::AWAY_CLUB) as *const usize) };
    if read_i8(m.addr() + 0) == 0 {
        let p = base.side0_manager();
        let n = *(G_STAFF_COUNT as *const i32);
        if !p.is_null() && *(p.addr() as *const i32) >= n - 0x10 && *(p.addr() as *const i32) < n && (p.classification() as i8) != 0 && exe::human_manager_is_on_holiday(*(G_HUMAN_MANAGER as *const usize), p) == 0 {
            if base.side0_manager_tactic_slot() == 0 || exe::database_is_national_team(club_of(side)) != 0 || exe::human_manager_controls_reserve_team(*(G_HUMAN_MANAGER as *const usize), p) != 0 {
                return;
            }
        }
    }
    if m.pending_incident_count() != 0 {
        return;
    }
    let staff = base.addr() + engine::MATCH_MANAGERS;
    let mut store = read_i8(m.addr() + 0) == 0;
    if base.side0_manager_substitutions_left() != 0 && goalkeeper {
        call(FN_MATCH_MAN_MAKE_SUBSTITUTIONS, staff, [1, 0, 0, 0, 0]);
    } else if read_i8(m.addr() + 0) != 0 {
        store = false;
    } else {
        call(FN_MATCH_MAN_REASSIGN_POSITIONS, staff, [0, 0, 0, 0, 0]);
        call(FN_MATCH_MAN_MAKE_SUBSTITUTIONS, staff, [0, 0, 0, 0, 0]);
        let l = j.side();
        let main = if l != 0 { read_i8(t + fixture::AWAY_SIDE_MARK) } else { read_i8(t + fixture::HOME_SIDE_MARK) } == 0;
        let v = exe::tactics_find_captain_slot(*(G_TACTICS as *const usize), club_of(l), main as u32, 0);
        if j.addr() == m.player(l, v as isize as usize).addr() {
            let l = j.side();
            let main = if l != 0 { read_i8(t + fixture::AWAY_SIDE_MARK) } else { read_i8(t + fixture::HOME_SIDE_MARK) } == 0;
            let k = exe::match_man_find_captain_slot(m.addr() + engine::MATCH_MANAGERS + l as isize as usize * 0xd0);
            call(FN_TACTICS_SET_CAPTAIN_FROM_SLOT, *(G_TACTICS as *const usize), [club_of(l) as u32, k as u8 as u32, main as u32, 0, 0]);
        }
        *((m.addr() + if j.side() == 0 { 0xf59e } else { 0xf5a2 }) as *mut usize) = 0;
        exe::cm3_match_engine_get_goalkeeper(m, j.side());
    }
    if store {
        let l = j.side() as isize;
        *((m.addr() as isize + l * 2 + (engine::LAST_SUBSTITUTION_TICK as isize)) as *mut i16) = m.clock();
    }
    exe::cm3_match_engine_recalc_side_score(m, j.side());
    exe::cm3_match_engine_assign_marking_targets(m);
}

/// Hook entry for 0x6cda20 (player_left_pitch_with): player `j` leaves the pitch (injury or sending-off): records the
/// minute, removes him from the grid and, unless a human manager handles it, the staff replace the goalkeeper or
/// rebuild the team and pick a new captain; finally recomputes the side's strength and man-marking. `ja_fora` skips the
/// minute and grid steps.
pub(crate) unsafe extern "thiscall" fn player_left(m: usize, j: usize, ja_away: u32) {
    player_left_pitch_with(Engine(m), MatchPlayer(j), ja_away as u8, &mut |rotina, this, a| {
        match rotina {
            0x6e1aa0 => {
                let f: unsafe extern "thiscall" fn(usize) = core::mem::transmute(FN_MATCH_MAN_REASSIGN_POSITIONS);
                f(this);
            }
            0x6e1090 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(FN_MATCH_MAN_MAKE_SUBSTITUTIONS);
                f(this, a[0]);
            }
            _ => {
                let f: unsafe extern "thiscall" fn(usize, usize, i8, u32) -> u32 = core::mem::transmute(FN_TACTICS_SET_CAPTAIN_FROM_SLOT);
                f(this, a[0] as usize, a[1] as u8 as i8, a[2]);
            }
        }
        0
    })
}

// Ports of 0x6e1aa0 and 0x6e1090 (the staff redo the team and make the substitution, match_man.cpp): units of the
// fita ate serem portadas.

/// Codigo do lance -> multiplicador do risco de quem tem a bola (tabelas 0x6d08b0/0x6d0884).
pub(crate) const RISK_BY_MOVE: [u8; 0x2f] = [0, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 1, 10, 10, 10, 10, 10, 10, 2, 10, 3, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 2, 4, 10, 10, 10, 10, 10, 10, 5, 6, 7, 8, 2, 2, 9];

/// `0x6cfe10` (ret 0x14, match_eng.cpp, ~2.6 KB) with the calls that change the game injected (`exe::injury_get_player_injury` current injury,
/// which first updates it; `injure` applies the injury): a tackle between `a` and `b` (incidents `tipo_a`/`tipo_b`) may
/// injure either.
///
/// Each has a chance (random(random(102)), above 50 redone by random(random(76)) in 2/3) and a risk of 4 (6 if already
/// injured, with the type's severity `exe::injury_get_type_category` and the chance doubled in 24/25), adjusted by stamina (10000 / max(1000,
/// +0x4d/2 + 5000)), by the player sheet (+0x2d, always `a`'s deciding the branch) and by the injury grade (`exe::injury_get_recurring_injury_level`).
///
/// `a` without stamina (< 4000) is injured on the spot (−1). With `direto`, only `a` is at risk: random(50000) below 10
/// × risk injures by severity, or by random(11).
///
/// Otherwise each one is at risk: whoever has the ball adds risk from the other's incident (the other's +0xd9 × table
/// factor), incident 5 divides by +0x79; an injured player picks the type by severity (with the other player, 1..=9;
/// without, 1..=5) or at random, and incident 5 has its own types (6, 9, 10).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn tackle_injury_with(m: Engine, a: MatchPlayer, kind_a: i16, b: usize, kind_b: i16, direct: u8, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let injuries = read_usize(G_INJURY);
    let f4 = |a: usize| read_f32(a.addr()) as f64;
    let d8 = |a: usize| read_f64(a.addr());
    let mut chance = [0i8; 2];
    let mut grav = [-1i8; 2];
    let mut f = [4.0f32; 2];
    for c in chance.iter_mut() {
        *c = random(random(0x66)) as i8;
        if *c > 0x32 && random(3) != 0 {
            *c = random(random(0x4c)) as i8;
        }
    }
    for (k, p) in [(0usize, a.addr()), (1, b)] {
        if p == 0 {
            continue;
        }
        let person = read_usize(p + match_player::STAFF);
        let e = call(FN_INJURY_GET_PLAYER_INJURY, injuries, [person as u32, 0, 0, 0, 0]) as usize;
        if e != 0 {
            f[k] = 6.0;
            grav[k] = exe::injury_get_type_category(injuries, read_i8(e)) as i8;
            if random(0x19) != 0 {
                chance[k] = (chance[k] as u8).wrapping_shl(1) as i8;
            }
        }
        let mut x = (read_f32(p + match_player::STAMINA) as f64) * f4(0x968f18) + f4(0x968db0);
        if !(x > f4(0x96d2dc)) {
            x = f4(0x96d2dc);
        }
        let q = f4(0x96d1b0) / x * f[k] as f64;
        // the branch follows `a`’s record (as in the original), the value a of the player himself
        let branch = a.player().injury_proneness();
        let val = read_i8(read_usize(p + match_player::PLAYER) + player_sheet::INJURY_PRONENESS) as i32;
        let v = if branch > 10 { val as f64 * q * f4(0x96afc4) } else { ((val - 10) as f64 * f4(0x96afc4) + f4(0x968e70)) * q };
        f[k] = v as f32;
        if exe::injury_get_recurring_injury_level(injuries, person) != 0 {
            let mut t = exe::injury_get_recurring_injury_level(injuries, person) as i8 as f64 * d8(0x968968) + d8(0x968940);
            if t > d8(0x968930) {
                t = f4(0x969584);
            }
            f[k] = (t * f[k] as f64) as f32;
        }
    }
    let injure = |c: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, kind: u32, chance: u32, p: usize, o: usize| {
        c(0x6d0980, m.addr(), [kind, chance, p as u32, o as u32, 0]);
    };
    if !a.is_null() && (a.stamina() as f64) < f4(0x96d40c) {
        injure(call, u32::MAX, 0, a.addr(), 0);
        return;
    }
    if direct != 0 && !a.is_null() {
        if random(50000) >= ftol(f[0] as f64 * f4(0x968a78)) {
            return;
        }
        let kind = if (1..=5).contains(&grav[0]) {
            grav[0] as u32
        } else {
            match random(11) {
                0..=2 => 1,
                3..=5 => 3,
                6 | 7 => 4,
                8 | 9 => 2,
                _ => 5,
            }
        };
        let word = chance[0] as u8 as u32 | (chance[1] as u8 as u32) << 8 | (grav[0] as u8 as u32) << 16 | (grav[1] as u8 as u32) << 24;
        injure(call, kind, word, a.addr(), 0);
        return;
    }
    let jog = [a.addr(), b];
    let code = [kind_a, kind_b];
    for i in 0..2 {
        let p = jog[i];
        if p == 0 {
            continue;
        }
        let o = jog[1 - i];
        if p == m.ball_holder().addr() && o != 0 {
            let c = code[1 - i];
            let d9 = read_f32(o + match_player::STRENGTH) as f64;
            let r = if (1..=0x2f).contains(&c) { RISK_BY_MOVE[c as usize - 1] } else { 10 };
            match r {
                4 => {
                    f[i] = (d9 * d8(0x968fd0) * f[i] as f64) as f32;
                    chance[i] = ftol(chance[i] as f64 * d8(0x9689c0)) as i8;
                }
                8 | 9 => {
                    let k = if r == 8 { d8(0x96afd8) } else { d8(0x96d450) };
                    f[i] = (d9 * k * f[i] as f64) as f32;
                    chance[i] = (chance[i] as u8).wrapping_shl(1) as i8;
                }
                _ => {
                    let k = [0x96d440, 0x96d430, 0x967880, 0x96d438, 0, 0x968fd0, 0x968a98, 0x96d448, 0, 0, 0x968918][r as usize];
                    f[i] = (d9 * d8(k) * f[i] as f64) as f32;
                }
            }
        }
        if code[i] == 5 {
            let r79 = read_f32(p + match_player::AGILITY) as f64;
            let x = if r79 > d8(0x968950) { r79 } else { d8(0x968950) };
            f[i] = (f4(0x968a78) / x * f[i] as f64) as f32;
        }
        if random(50000) >= ftol(f[i] as f64 * f4(0x968a78)) {
            continue;
        }
        let ch = chance[i] as u8 as u32;
        let g = grav[i];
        if code[i] == 5 {
            if matches!(g, 6 | 9 | 10) {
                injure(call, g as u32, ch, p, 0);
                return;
            }
            let t = match random(5) {
                0..=2 => 9,
                3 => 6,
                _ => 10,
            };
            injure(call, t, ch, p, 0);
        } else if m.ball_height() == ball_height::IN_THE_AIR && o != 0 {
            injure(call, 0xb, ch, p, o);
        } else if o == 0 {
            if (1..=5).contains(&g) {
                injure(call, g as u32, ch, p, 0);
                return;
            }
            match random(11) {
                1..=3 => injure(call, 3, ch, p, 0),
                4 | 5 => injure(call, 4, ch, p, 0),
                6 | 7 => {
                    injure(call, 2, ch, p, 0);
                    injure(call, 5, ch, p, 0);
                }
                8 => injure(call, 5, ch, p, 0),
                _ => injure(call, 1, ch, p, 0),
            }
        } else {
            if (1..=9).contains(&g) {
                injure(call, g as u32, ch, p, o);
                return;
            }
            let t = random(9) + 1;
            injure(call, t as u32, ch, p, o);
        }
    }
}

/// Decides whether players `a` and/or `b` get injured in a tackle (risk by move type, stamina, injury proneness; with
/// `direto` only `a` risks it) and injures them; thin wrapper over tackle_injury_with with the real calls.
pub(crate) unsafe extern "thiscall" fn tackle_injury(m: usize, a: usize, kind: u32, b: usize, kind_b: u32, direct: u32) {
    tackle_injury_with(Engine(m), MatchPlayer(a), kind as u16 as i16, b, kind_b as u16 as i16, direct as u8, &mut |rotina, this, x| match rotina {
        0x62ed70 => {
            let f: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(FN_INJURY_GET_PLAYER_INJURY);
            f(this, x[0] as usize) as u32
        }
        _ => {
            let f: unsafe extern "thiscall" fn(usize, u32, u32, usize, usize) = core::mem::transmute(FN_CM3_MATCH_ENGINE_INJURE_PLAYER);
            f(this, x[0], x[1], x[2] as usize, x[3] as usize);
            0
        }
    })
}

// Ports of 0x62ed70 (current injury: updates the record through 0x62c680) and 0x6d0980 (applies the injury,
// allocating): tape units.
pub(crate) static GET_PLAYER_INJURY_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_62ED70: Prologue = Prologue { address: 0x62ed70, bytes: &[0x81, 0xec, 0x00, 0x02, 0x00, 0x00] };

/// Gate for Injury::get_player_injury (`exe::injury_get_player_injury`): records it on the comparison tape when recording, else just calls it.
pub(crate) unsafe extern "thiscall" fn gate_get_player_injury(l: usize, person: usize) -> usize {
    let o: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(GET_PLAYER_INJURY_TRAMPOLINE.load(Relaxed));
    if !is_recording() {
        return o(l, person);
    }
    call_recording(FN_INJURY_GET_PLAYER_INJURY, l, [person as u32, 0, 0, 0, 0], || o(l, person) as u32) as usize
}

/// Chooses which of the club's three kits (colour pairs +0x83/+0x87, +0x8b/+0x8f, +0x93/+0x97) to wear against `outro`:
/// the first whose second colour does not clash with the opponent's colour (or any kit when `qualquer`). Returns 1, 2
/// or 3; 1 if a pair has a zero colour or none fits, 2 if the 2nd or 3rd kit is missing; 0 (with an error) for a
/// missing club.
pub(crate) unsafe extern "C" fn kit(club: usize, other: usize, any: u32) -> u8 {
    let other = Club(other);
    let club = Club(club);
    if club.is_null() || other.is_null() {
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
        return 0;
    }
    let any = any as u8 != 0;
    let colour_other = if any {
        0
    } else {
        let c = other.back_colour1();
        if c != 0 { c } else { read_usize(G_COLOUR_TABLE) + read_i32(KEY_COLOUR_WHITE) as usize * 58 }
    };
    let (mut x, mut y) = (0usize, 0usize);
    let mut k = 0u8;
    loop {
        match k {
            0 => (x, y) = (club.fore_colour1(), club.back_colour1()),
            1 | 2 => {
                (x, y) = if k == 1 { (club.fore_colour2(), club.back_colour2()) } else { (club.fore_colour3(), club.back_colour3()) };
                if x == 0 || y == 0 {
                    return 2;
                }
            }
            _ => return 1,
        }
        if exe::shared_return_zero(x, y) != 0 {
            exe::shared_return_one(&mut x, &mut y);
        }
        k += 1;
        if any || (y != 0 && x != 0 && exe::database_colours_clash(y, colour_other) == 0) {
            break;
        }
    }
    if x == 0 || y == 0 { 1 } else { k }
}

/// { `exe::update_player_reputation_after_match` } (cdecl, match_eng.cpp, ~3.9 KB): after a match, develops the three ratings of the person's player sheet
/// (+0x61: +0x9, +0xb, +0xd, up to 10000) from his match rating `nota`.
///
/// The `nivel` comes from the competition (`comp`: −2 of byte 5; with +0x40, the average of the club reputation/500 and
/// the match's +0x69; otherwise +0x69, at least 15 for national teams 0x76d940; up to 20). Each rating converges
/// towards rating + (nivel/2 + 5) × deviation × 50, with the deviation of `nota` from the league average (0xb74350;
/// squared, keeping the sign, when below) and divisors by the rating's age (/1000 + 16) minus the level; with `forte`,
/// the value 250 × nivel × nota / average acts as a floor. Floors A/B/C rise with reputation (+0x80 of `rep`) and
/// rating in big national team or cup games (codes +0x30/+0x32 of the competition).
///
/// The change in rating +0xb gives the morale adjustment (`exe::match_player_adjust_morale` on the match player, or `staff_adjust_morale` on the person) by
/// random draw, up to ±20. Then the ratings are clamped to the band of the potential (+0x5) and of age (250/300/375/500
/// × (2 − rating/10000)), and +0xb pulls the club reputation (`exe::contract_manager_get_contract_for_club`, age +0x18 up to 19, CRT power 3). With `jm`
/// (the match player) the new values are also written to its +0x47/+0x49/+0x4b.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn develop_player(jm: usize, person: usize, club: usize, rep: usize, comp: usize, rating: f32, average_b: u32, strong: u32) {
    let jm = MatchPlayer(jm);
    let comp = Fixture(comp);
    let person = Staff(person);
    let rep = Club(rep);
    let club = Club(club);
    let d8 = |a: usize| read_f64(a);
    let sheet = || person.player();
    let of_game = comp.competition();
    let injury_word_0c = || rep.reputation() as i32;
    // the competition level
    let mut level: i8 = if read_i32(comp.addr()) == -2 {
        5
    } else {
        let n = if (comp.home_side_mark() as i8) != 0 {
            Some(((injury_word_0c() / 500 + of_game.reputation() as i32) / 2) as i8)
        } else if read_usize(G_NATIONAL_TEAMS) != 0 && exe::national_teams_is_finals_comp(read_usize(G_NATIONAL_TEAMS), of_game) != 0 {
            let v = of_game.reputation();
            if v <= 0xf { None } else { Some(v as i8) }
        } else {
            Some(of_game.reputation() as i8)
        };
        match n {
            None => 15,
            Some(n) => n.min(20),
        }
    };
    let mut factor = rating;
    if !jm.is_null() && !((rating as f64) < read_f64(rdata::F64_8)) {
        if jm.goals() == 0 {
            factor = (rating as f64 * (read_f32(rdata::F32_0_9090908766) as f64)) as f32;
        }
        if (jm.assists() as i8) == 0 {
            factor = (factor as f64 * (read_f32(rdata::F32_0_9523810148) as f64)) as f32;
        }
        if (jm.penalties_taken() as i8) != jm.penalties_scored() {
            factor = (factor as f64 * (read_f32(rdata::F32_0_9523810148) as f64)) as f32;
        }
        if jm.red_cards() != 0 {
            factor = (factor as f64 * (read_f32(rdata::F32_0_9090908766) as f64)) as f32;
        }
    }
    // the ”age” of each rating: /1000 + 16, with a minimum
    let age = |o: usize, min: i8| ((read_i16(sheet().addr() + o) as i32 / 1000) as i8).wrapping_add(0x10).max(min);
    let nivel0 = level as i16;
    let div_b = (age(player_sheet::CURRENT_REPUTATION, 0x16) as i16).wrapping_sub(nivel0);
    let mut grande = false;
    let ja_national_team = exe::database_is_national_team(club) != 0;
    let div_9 = if ja_national_team
        || (read_i32(comp.addr()) == -2 && (club.nation().addr() as i32) != 0 && (club.nation().addr() as i32) == (person.nation().addr() as i32))
        || (!of_game.is_null() && (of_game.nation().addr() as i32) == (person.nation().addr() as i32))
        || (club.nation().addr() as i32) == (person.nation().addr() as i32)
    {
        grande = true;
        (age(9, 0x16) as i16).wrapping_sub(nivel0)
    } else {
        let v = (((0xca - nivel0 as i32 * 10) as i16 as i32 + (age(9, 0x16) as i16).wrapping_sub(nivel0) as i32) / 2) as i16;
        v.max(4)
    };
    // floors: (A, B, C) for +0xb, +0x9, +0xd
    let (mut pa, mut pb, mut pc) = (1i32, 1i32, 1i32);
    let floor = |p: f64, flag: bool| -> (i32, i32, i32) {
        let a = ftol(if p < read_f64(rdata::F64_7000) { p } else { read_f64(rdata::F64_7000) });
        let pk = p * read_f64(rdata::F64_0_6666666667);
        let c = ftol(if pk < read_f64(rdata::F64_5500) { pk } else { read_f64(rdata::F64_5500) });
        (a, if flag { a } else { c }, c)
    };
    let div_d: i16;
    if exe::database_is_national_team(club) != 0 {
        div_d = (age(player_sheet::WORLD_REPUTATION, 0x15) as i16).wrapping_sub(nivel0);
        if (comp.category() as i8) == 0xa
            && *(G_NATIONAL_TEAMS as *const usize) != 0
            && exe::national_teams_is_finals_comp(read_usize(G_NATIONAL_TEAMS), of_game) != 0
            && of_game.reputation() >= 0x11
            && !((factor as f64) < read_f64(rdata::F64_7))
            && injury_word_0c() > 0x157c
        {
            let c32 = comp.round_prefix();
            let c30 = comp.round_name();
            if (0x41f..=0x426).contains(&c32) || c30 == 0x8c {
                (pa, pb, pc) = floor((injury_word_0c() - 0x1194) as f64 * (factor as f64 - read_f64(rdata::F64_7)), grande);
            } else {
                let lim = match c30 {
                    0x14 => Some((0x1194, 0x96af90, 0x9690b8)),
                    0x78 => Some((0xfa0, 0x96af90, 0x96d480)),
                    0x82 => Some((0xfa0, 0x96af90, 0x968dc8)),
                    0x96 => Some((0xfa0, 0x969000, 0x96d478)),
                    _ => None,
                };
                if let Some((menos, k, teto)) = lim {
                    let p = (injury_word_0c() - menos) as f64 * (factor as f64 - d8(k));
                    let v = ftol(if p < d8(teto) { p } else { d8(teto) });
                    (pa, pb, pc) = (v, v, v);
                }
            }
        }
    } else if (comp.category() as i8) != 8 {
        div_d = (0xca - nivel0 as i32 * 10) as i16;
    } else {
        let c32 = comp.round_prefix();
        let c30 = comp.round_name();
        if (0x43d..=0x448).contains(&c32) {
            div_d = (age(player_sheet::WORLD_REPUTATION, 0x15) as i16).wrapping_sub(nivel0).wrapping_add(1);
            if !((factor as f64) < read_f64(rdata::F64_8)) && injury_word_0c() > 0x157c {
                let p = (injury_word_0c() - 0x157c) as f64 * (factor as f64 - read_f64(rdata::F64_8));
                pa = ftol(p * read_f64(rdata::F64_0_5555555556));
                let c = ftol(p * read_f64(rdata::F64_0_3333333333));
                pb = if grande { pa } else { c };
                pc = c;
            }
        } else if matches!(c30, 0x78..=0x7c | 0x82..=0x87 | 0x96..=0x9b) {
            let id = age(player_sheet::WORLD_REPUTATION, 0x15);
            level = of_game.reputation() as i8;
            div_d = (id as i16).wrapping_sub(level as i16);
            if !((factor as f64) < read_f64(rdata::F64_7_5)) && injury_word_0c() > 0x157c {
                (pa, pb, pc) = floor((injury_word_0c() - 0x1194) as f64 * (factor as f64 - read_f64(rdata::F64_7)), grande);
            }
        } else {
            div_d = (0xca - nivel0 as i32 * 10) as i16;
        }
    }
    // the rating’s deviation from the league average
    let average = || {
        let g = read_usize(G_PLAYER_STATS);
        let (soma, n) = if average_b as u8 != 0 { (0x20, 0x28) } else { (0x10, 0x18) };
        if read_f64(g + n) == read_f64(rdata::F64_0) { read_f64(rdata::F64_6_8) } else { read_f64(g + soma) / read_f64(g + n) }
    };
    let mut desvio = rating as f64 - average();
    if desvio < (read_f32(rdata::F32_0) as f64) {
        desvio *= desvio.abs();
    }
    let st = sheet();
    let (v9, vb, vd) = (st.home_reputation() as i32, st.current_reputation() as i32, st.world_reputation() as i32);
    let step_towards = (level as i32 as f64 * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_5)) * desvio * read_f64(rdata::F64_50);
    let mut n9 = ftol(v9 as f64 + step_towards);
    let mut nb = ftol(vb as f64 + step_towards);
    let mut nd = ftol(vd as f64 + step_towards);
    if strong as u8 != 0 {
        let mut c = ftol((level as i32 * 250) as f64 * rating as f64 / average());
        if desvio < (read_f32(rdata::F32_0) as f64) {
            c = ftol(c as i16 as f64 * rating as f64 / average());
        }
        let c16 = c as i16;
        if c16 > nb as i16 {
            nb = c;
        }
        if c16 > n9 as i16 {
            n9 = c;
        }
        if c16 > nd as i16 {
            nd = c;
        }
    }
    let new_b = ((div_b as i32 - 1) * vb + nb as i16 as i32) / div_b as i32;
    let new_9 = ((div_9 as i32 - 1) * v9 + n9 as i16 as i32) / div_9 as i32;
    let new_d = ((div_d as i32 - 1) * vd + nd as i16 as i32) / div_d as i32;
    // morale by the difference in rating +0xb
    let base = if vb as i16 > 1 { vb } else { 1 };
    let dif = new_b as i16 as i32 - vb;
    let x = ftol(dif as f64 * read_f64(rdata::F64_300) / base as f64 + (rating as f64 + read_f64(rdata::F64_1)) * read_f64(rdata::F64_0_5)) as i16;
    let mut m: i16 = if x > 0 {
        (random(3) + (x as i32).min(dif)) as i16
    } else if x == 0 {
        0
    } else {
        let v = x as f64 * read_f64(rdata::F64_1_5);
        let t = if v > dif as f64 { v } else { dif as f64 };
        ftol(t - random(3) as f64) as i16
    };
    if m < 0 {
        let r = random(person.determination() as i32) + 1;
        m = ftol(m as f32 as f64 / (r as f64 * read_f64(rdata::F64_0_25))) as i16;
    }
    let delta = random(m.clamp(-20, 20) as i32);
    if !jm.is_null() {
        exe::match_player_adjust_morale(jm, delta as i8);
    } else {
        exe::staff_adjust_morale(person, (delta as i8) as u32, 1);
    }
    // the potential and age bands
    let st = sheet();
    let (cb, c9, cd) = (st.current_reputation(), st.home_reputation(), st.world_reputation());
    let f_b = (read_f64(rdata::F64_2) - cb as f64 * read_f64(rdata::F64_0_0001)) as f32;
    let f_9 = (read_f64(rdata::F64_2) - c9 as f64 * read_f64(rdata::F64_0_0001)) as f32;
    let f_d = (read_f64(rdata::F64_2) - cd as f64 * read_f64(rdata::F64_0_0001)) as f32;
    let lim = (level as i16 as i32 * 300 + 4000) as i16;
    let pot = st.current_ability() as i32;
    let band = |new: i32, current: i16, lo: i32, hi: i32| -> i32 {
        let mx = lim.max(current);
        let v = if (new as i16) < mx { new as i16 } else { mx } as i32;
        if lo > v { lo } else if hi >= v { v } else { hi }
    };
    let preso = |current: i16, f: f32, low: f64, high: f64, t: i32| -> i32 {
        let t = t as i16 as f32 as f64;
        let smaller = current as f32 as f64 - f as f64 * low;
        if smaller > t {
            return ftol(smaller);
        }
        let greater = high * f as f64 + current as f32 as f64;
        ftol(if greater < t { greater } else { t })
    };
    let lo = pot * 50 - 3750;
    let tb = band(new_b, cb, lo, pot * 50 + 2500);
    let mut rb = preso(cb, f_b, read_f32(rdata::F32_250) as f64 , read_f32(rdata::F32_300) as f64 , tb);
    let t9 = band(new_9, c9, lo, pot * 50 + 2500);
    let r9 = preso(c9, f_9, read_f32(rdata::F32_250) as f64 , read_f32(rdata::F32_375) as f64 , t9);
    let td = band(new_d, cd, pot * 50 - 10000, pot * 50 + 1250);
    let rd = preso(cd, f_d, read_f32(rdata::F32_500) as f64 , (level as i32 * 100) as f64, td);
    // the club’s reputation pulls +0xb
    if exe::database_is_national_team(club) == 0 && level > 10 {
        let e = Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), person, club));
        if !e.is_null() {
            let mut id = (person.age() as i8) as i32 as f32;
            if read_f32(rdata::F32_19) < id {
                id = 19.0;
            }
            let k = (game_pow(id as f64 * read_f64(rdata::F64_0_05263157895), read_f64(rdata::F64_3)) * read_f64(rdata::F64_0_5)) as f32 as f64;
            let r = club.reputation() as f64;
            let target = match (e.squad_status() as i8) as u8 >> 4 {
                1 => ftol(r * k * read_f64(rdata::F64_1_2)),
                2 => ftol(r * k * read_f64(rdata::F64_1_1)),
                3 | 5 => ftol(r * k),
                4 => ftol(r * k * read_f64(rdata::F64_0_8)),
                _ => 0,
            };
            if (rb as i16) < target as i16 {
                rb = ftol(target as i16 as f64 * read_f64(rdata::F64_0_1) + rb as i16 as f64 * read_f64(rdata::F64_0_9));
            }
        }
    }
    let end = |v: i32, p: i32| -> i16 {
        let v = (v as i16).min(10000);
        if v < p as i16 { p as i16 } else { v }
    };
    let (b, n, d) = (end(rb, pa), end(r9, pb), end(rd, pc));
    if !jm.is_null() {
        jm.set_new_world_reputation(d);
        jm.set_new_current_reputation(b);
        jm.set_new_home_reputation(n);
    } else {
        let st = sheet();
        st.set_current_reputation(b);
        st.set_home_reputation(n);
        st.set_world_reputation(d);
    }
}

/// `CM3_MATCH_ENGINE::get_opposition_challenge` (`0x6c87e0`, ret 0x24, `match_eng.cpp`, ~5.3 KB): picks which of the
/// active opponents in the ball's cell challenges move `tipo` of `atacante` (or of side `lado`, with no attacker).
///
/// The ball's distance to goal (table `0xa15e44`, 1000 outside it) gives the difficulty `dist`. Each standing opponent
/// (`+0x2b` < 2) gets a weight: 3.5 with `+0x8ea9` = 4, otherwise by the tactical marks (`0x7163c0`, or the side's
/// strategy byte with 0x200) 0.5, 4 or 2; times 0.05 far from goal, 2.25 if he marks the attacker (`+0x1a6`), doubled
/// if he chases him (`+0x1aa`), the random draw by reading of the game (`+0x106`) and the attacker's `+0x19c`, form
/// (`+0x24`, `+0x106`, `+0x75`), stamina (`+0x4d`, outside table 1), 1/4 with the side's strategy 5; at least 0.05.
///
/// Each `tipo` has its own contest: random draw(k / weight) against `+0x10d` + `+0x10a` − `dist` (variants for
/// 0x11/0x12, 0x15 with the 5th power (CRT `pow`) of how many are in the cell, 0x6c with 10.5 − `dist`). The winner
/// receives a code and the alternative moves; offside (`0x6cb780`) and position decide `*arriscado`, the value
/// (`0x7165b0`, `0x5407e0`, `0x6f5b20`) chooses between the moves, and control (`0x70d690`) gives the score. The one
/// with the highest score is written to `*nota`/`*lance` and tires (`0x6f56c0` with −1). Returns that opponent or 0.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn opposition_challenge(m: usize, atacante: usize, side: i8, kind: i8, a: *mut u8, b: *mut u8, rating: *mut i16, lance: *mut i8, risky: *mut i8, free: u8) -> usize {
    let m = Engine(m);
    let atacante = MatchPlayer(atacante);
    *risky = 0;
    let side = if !atacante.is_null() { atacante.side() } else { side };
    let flag = (side == 0) as i32;
    if m.ball_height() == ball_height::HELD_BY_GOALKEEPER && (atacante.addr() == m.goalkeeper() || atacante.addr() == m.goalkeeper_side1()) {
        return 0;
    }
    let bx = m.ball_x() as i32;
    let by = m.ball_y() as i32;
    let cx = ((bx - 4).abs()) as i8;
    let cy = ((if flag == 1 { by - 11 } else { by }).abs()) as i8;
    let base = if (0..=8).contains(&cx) && (0..=11).contains(&cy) { read_f32(G_CELL_DISTANCE_TABLE + (cy as usize * 9 + cx as usize) * 4) } else { read_f32(rdata::F32_1000) };
    let mut dist = (base as f64 + read_f64(rdata::F64_0_5)) as f32;
    if dist as f64 > read_f64(rdata::F64_1) {
        let x = dist as f64 * read_f64(rdata::F64_0_5);
        dist = (x * x + x + read_f64(rdata::F64_1)) as f32;
    }
    let distf = dist as f64;
    let mut best = 0usize;
    let mut counted = false;
    let mut more_near_r = 0i8;
    let mut colegas_a_frente = 1i8;
    let cell = m.cell(bx as i8, by as i8);
    let n = || *cell.count(flag as i8) as i32;
    let mut i = 0;
    while i < n() {
        let q = cell.occupant(flag as i8, i as i8);
        i += 1;
        let Some(p) = q else { continue };
        if p.position() < 0 || p.busy() >= 2 {
            continue;
        }
        // the weight stays in the register (double precision) between calculations; the in-memory copy is float
        let mut v: f64 = if m.ball_height() == ball_height::IN_THE_AIR {
            read_f32(rdata::F32_3_5) as f64
        } else if (exe::match_player_get_instructions(p) as u32) & 0x200 != 0 {
            let e = read_u32(m.addr() + engine::TACTICS_FLAGS + formation_fields::SIZE * flag as usize);
            if e & 0x20 != 0 {
                read_f32(rdata::F32_0_5) as f64
            } else if e & 0x40 != 0 {
                read_f32(rdata::F32_4) as f64
            } else {
                read_f32(rdata::F32_2) as f64
            }
        } else if (exe::match_player_get_instructions(p) as u32) & 0x800 != 0 {
            read_f32(rdata::F32_0_5) as f64
        } else if (exe::match_player_get_instructions(p) as u32) & 0x1000 != 0 {
            read_f32(rdata::F32_4) as f64
        } else {
            read_f32(rdata::F32_2) as f64
        };
        let mut weight = v as f32;
        if distf > read_f64(rdata::F64_5) {
            v *= read_f32(rdata::F32_0_05000000075) as f64;
            weight = v as f32;
        }
        if !atacante.is_null() {
            if atacante.addr() == p.last_fouled_by() {
                v *= read_f32(rdata::F32_2_25) as f64;
                weight = v as f32;
            }
            if p.marking_target() == atacante {
                v += v;
                weight = v as f32;
            }
            if m.ball_height() < 4 {
                let leitura = p.moment_decisions() as i32;
                let r1 = random(0x1e - leitura);
                let r2 = random(0x1e - leitura);
                let k = (atacante.ball_control() as i32).wrapping_add(r2.wrapping_sub(r1).wrapping_mul(6)) as i16;
                v = (k as f64 * read_f64(rdata::F64_0_0025) + read_f64(rdata::F64_1)) * weight as f64;
            }
        }
        let form = (p.yellow_cards() as i32 * p.moment_decisions() as i32) as f64;
        weight = (((read_f64(rdata::F64_0_075) - form * read_f64(rdata::F64_0_0025)) * p.aggression() as f64 + read_f64(rdata::F64_0_5)) * v) as f32;
        if exe::match_player_get_position(p) != 1 {
            weight = (p.stamina() as f64 * read_f64(rdata::F64_1ENEG_08) * p.stamina() as f64 * weight as f64) as f32;
        }
        if read_i8(m.addr() + flag as usize + engine::SIDE_STANCE) == 5 {
            weight = (weight as f64 * read_f64(rdata::F64_0_25)) as f32;
        }
        if (weight as f64) < read_f64(rdata::F64_0_05) {
            weight = f32::from_bits(0x3d4ccccd);
        }
        let summed = (p.moment_work_rate() as i32 + p.moment_positioning() as i32) as f64;
        // the contest: random roll(k / weight) below the target
        let contest = |k: i32| random(ftol(k as f64 / weight as f64));
        let atacante_t1 = || !atacante.is_null() && exe::match_player_get_position(atacante) == 1;
        let bit100 = p.action() & 0x100 != 0;
        let letras = || match random(4) {
            0 => (0x2a, 0x2c),
            1 => (0x2d, 0x2c),
            2 => (0x2b, 0x2c),
            _ => (0x2e, 0x2c),
        };
        // (code, play, alternative)
        let won: Option<(i8, i8, i8)> = match kind {
            0xc..=0xe => {
                let k = if atacante_t1() { 3 } else if bit100 { 10 } else { 20 };
                let target = (summed - distf) as f32;
                if (contest(k) as f32) < target {
                    let (l, a2) = letras();
                    Some((0x22, l, a2))
                } else {
                    None
                }
            }
            0xf | 0x10 | 0x67 => {
                let k = if atacante_t1() { 3 } else if bit100 { 5 } else { 10 };
                let target = (summed - distf) as f32;
                if (contest(k) as f32) < target {
                    let (l, a2) = letras();
                    Some((0x21, l, a2))
                } else {
                    None
                }
            }
            0x11 | 0x12 => {
                let (perto, longe) = if kind == 0x11 { (12, 8) } else { (8, 4) };
                // None: vence direto; Some(k): disputa
                let k = if exe::match_player_get_position(p) == 1 {
                    if best != 0 || n() > 1 {
                        Some(0xc)
                    } else if flag == 0 {
                        if p.cell_y() > 0 || p.cell_x() != 4 { None } else { Some(2) }
                    } else if p.cell_y() < 0xb || p.cell_x() != 4 {
                        None
                    } else {
                        Some(2)
                    }
                } else if free != 0 {
                    Some(2)
                } else if atacante_t1() {
                    Some(3)
                } else if bit100 {
                    Some(longe)
                } else {
                    Some(perto)
                };
                let wins = match k {
                    None => true,
                    Some(k) => {
                        let target = summed - distf * read_f64(rdata::F64_0_5);
                        ((contest(k) + atacante.moment_pace() as i32) as f64) < target
                    }
                };
                if wins {
                    let (l, a2) = letras();
                    Some((0x13, l, a2))
                } else {
                    None
                }
            }
            0x15 | 0x25 | 0x2e | 0x38 => {
                let k: Option<i32> = if exe::match_player_get_position(p) == 1 {
                    let how_many = n() as f64;
                    let more = if p.cell_x() == 4 && matches!(p.cell_y(), 0 | 0xb) { read_f64(rdata::F64_10) } else { read_f64(rdata::F64_3) };
                    let q5 = game_pow(how_many, read_f64(rdata::F64_5));
                    Some(ftol(q5 * p.moment_decisions() as f64 + more))
                } else {
                    let r = random(if distf < read_f64(rdata::F64_2) { 100 } else { 10 });
                    if r as f64 > distf {
                        None
                    } else if bit100 || atacante_t1() {
                        Some(1)
                    } else {
                        Some(3)
                    }
                };
                let wins = match k {
                    None => true,
                    Some(k) => {
                        let r = random(ftol(p.jumping() as f64 + p.jumping() as f64)) + p.moment_positioning() as i32;
                        r > random(k as i16 as i32)
                    }
                };
                if wins {
                    let a2 = if random(5) != 0 { -1 } else { 0x2f };
                    Some((0x15, 0x2e, a2))
                } else {
                    None
                }
            }
            0x3b => {
                let k = if atacante_t1() { 3 } else if bit100 { 20 } else { 60 };
                let target = (summed - distf) as f32;
                if (contest(k) as f32) < target { Some((0xc, 0x32, 0x32)) } else { None }
            }
            0x6c => {
                let mut k = if atacante_t1() { 10 } else if bit100 { 500 } else { 1000 };
                let (x, y) = (m.ball_x(), m.ball_y());
                if (2..=6).contains(&x) && ((flag == 1 && (10..=11).contains(&y)) || (flag == 0 && (0..=1).contains(&y))) {
                    k += 0x514;
                }
                let target = (read_f64(rdata::F64_10_5) - distf) * p.aggression() as f64 + summed;
                if (contest(k) as f64) < target && m.ball_height() < 4 {
                    let (l, a2) = letras();
                    Some((0x22, l, a2))
                } else {
                    None
                }
            }
            0x6d => {
                let k = if exe::match_player_get_position(p) == 1 {
                    if (exe::match_player_is_in_penalty_area(p, (flag as u32) as u8) as u32) as u8 == 0 {
                        None
                    } else if m.shootout_state() != shootout::NONE {
                        Some(5)
                    } else if free != 0 {
                        Some(6)
                    } else {
                        Some(30)
                    }
                } else if free != 0 {
                    if p.moment_anticipation() != 0 { None } else { Some(2) }
                } else if bit100 {
                    Some(2)
                } else {
                    Some(4)
                };
                let wins = match k {
                    None => true,
                    Some(k) => {
                        let target = (summed - distf) as f32;
                        (contest(k) as f32) < target
                    }
                };
                if !wins {
                    None
                } else if m.ball_height() < 2 {
                    let (l, a2) = letras();
                    Some((0x22, l, a2))
                } else {
                    Some((0xc, 0x2e, 0x2e))
                }
            }
            _ => {
                let error: unsafe extern "C" fn(usize, usize, i32) = core::mem::transmute(FN_CRT_SPRINTF);
                error(0xde1f64, 0xa15954, kind as i32);
                write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
                None
            }
        };
        let Some((codigo, lance1, mut lance2)) = won else { continue };
        if !atacante.is_null() && !counted && kind != 0x3b && kind != 0x15 {
            more_near_r = exe::cm3_match_engine_check_clear_run_on_goal(m, atacante) as i8;
            let y = atacante.cell_y();
            let l = atacante.side();
            let mut count = 0i8;
            for k in 0..20 {
                let q = m.player(l, k);
                if q.position() >= 0 && ((l == 1 && q.cell_y() < y) || (l == 0 && q.cell_y() > y)) {
                    count += 1;
                }
            }
            colegas_a_frente = count;
            counted = true;
        }
        if more_near_r != 0 {
            *risky = 1;
        } else {
            let y = p.cell_y();
            let last = if p.side() == 0 {
                let u = m.lowest_y_player();
                y <= if u != 0 { read_i8(u + match_player::CELL_Y) } else { 0xc }
            } else {
                let u = m.lowest_y_player_side1();
                y >= if u != 0 { read_i8(u + match_player::CELL_Y) } else { -1 }
            };
            let follows = if last && random(10) == 0 {
                true
            } else {
                let c = p.position();
                (0..=10).contains(&c) && *((read_usize(m.addr() + engine::POSITION_TABLE + p.side() as usize * 4) + c as usize * 2) as *const i16) == 1 && random(2) == 0
            };
            if follows && colegas_a_frente == 0 && (exe::match_player_is_on_wing(p) == 0 || exe::match_player_is_in_own_third(p) == 0) {
                *risky = 1;
            }
        }
        let mut strength = random((exe::match_player_get_foul_chance(p, atacante) as u8) as i8 as i32);
        if !atacante.is_null() && exe::match_player_is_in_attacking_third(atacante) == 0 && *risky == 0 && p.yellow_cards() == 0 {
            let r1 = random(ftol(p.aggression() as f64));
            if r1 > random(0xc) {
                let skips = atacante.match_rating() as i32 <= random(1000) + 0x1d4c && {
                    let rel = exe::database_get_staff_reputation_for_viewer(atacante.staff(), p.staff(), 0) as i32;
                    rel <= random(10000)
                };
                if !skips {
                    strength = strength.wrapping_add(random(10));
                    if p.moment_decisions() != 0 {
                        lance2 = -1;
                    }
                }
            }
        }
        let leitura = p.moment_decisions() as i32;
        let b5c = || p.staff().sportsmanship() as i32;
        let arr = *risky as i32;
        let chosen: Option<i8> = 'e: {
            if kind == 0x15 {
                let fx = (exe::match_player_is_in_penalty_area(p, (flag as u32) as u8) as u32) as i8 as i32;
                if random(b5c() * 200 + fx * 1500 + 0xfa) == 0 {
                    break 'e Some(0x25);
                }
            }
            let fo = strength as i16 as i32;
            let fx = (exe::match_player_is_in_penalty_area(p, (flag as u32) as u8) as u32) as i8 as i32;
            let lim = ((leitura + 5) * p.yellow_cards() as i32 + fx * leitura * 14 + leitura * arr * 20) * 25 + 0x14;
            if fo > random(lim) {
                break 'e Some(lance1);
            }
            if lance2 > -1 {
                let fx = (exe::match_player_is_in_penalty_area(p, (flag as u32) as u8) as u32) as i8 as i32;
                let lim = (fx * (leitura + 10) + 10) * 500 + (b5c() + 100) * leitura * arr * 80;
                if fo * fo > random(lim) {
                    break 'e Some(lance2);
                }
            }
            if arr != 0 && exe::match_player_get_position(p) != 1 && !(distf < read_f64(rdata::F64_2)) && m.ball_height() != ball_height::IN_THE_AIR && leitura != 0 {
                break 'e None;
            }
            Some(codigo)
        };
        let Some(mut escolha) = chosen else { continue };
        let mut value_play = random(exe::match_player_get_challenge_score(p, &mut escolha, a, b) as i16 as i32);
        if kind == 0x11 && escolha != 0x29 {
            value_play = value_play.wrapping_add(random(ftol(p.moment_pace() as f64 * p.acceleration() as f64)));
        } else if kind == 0x12 && escolha != 0x29 {
            let c = p.moment_pace() as i32;
            value_play = value_play.wrapping_add(c * c);
        }
        let v16 = value_play as i16;
        let accepted = v16 > 0 || (exe::match_player_is_in_penalty_area(p, (p.side() as u8 as u32) as u8) as u32) as u8 != 0 || (leitura == 0 && p.moment_work_rate() as i32 > random(100));
        if !accepted {
            continue;
        }
        if best != 0 && v16 <= *rating {
            continue;
        }
        best = p.addr();
        *lance = escolha;
        *rating = v16;
    }
    if best != 0 {
        exe::match_player_drain_stamina(best, -1.0, *lance as i16);
    }
    best
}

/// 0x6bcbd0 (ret 0xc, match_eng.cpp) with the list copy injected (0x68d0d0), without random draws: sums into `*saida`
/// the pressure of the active opponents in `j`'s cell (the list for that side on the grid) and returns how many weigh
/// (2 per marker).
///
/// Whoever marks `j` (`exe::match_player_is_marked_by`) counts (`field_by_position` + 0x10a - `j`'s +0x19c / 20 - `j`'s +0x107) x 1.7; the others standing
/// (+0x2b >= 0), outside table 1 (`player_table`) and with +0x10a or bit 0x100 of +0x198, count (0x10a - ...) x 1.7 / (+0x2b
/// + 1).
///
/// With `lista`, the two that weigh the most (above 5) go into it as a 0x1be-byte copy.
pub(crate) unsafe fn pressure_on_player_with(m: Engine, j: MatchPlayer, out: *mut i16, list: usize, copy: &mut dyn FnMut(usize, usize)) -> u8 {
    *out = 0;
    let mut count = 0u8;
    let (mut melhor, mut v_melhor) = (0usize, -1000i32);
    let (mut segundo, mut v_segundo) = (0usize, -1000i32);
    let cell = m.cell(j.cell_x(), j.cell_y());
    let side = (j.side() == 0) as i8;
    let base = || j.moment_movement() as i32 + j.ball_control() as i32 / 20;
    let k = read_f64(rdata::F64_1_7);
    for i in 0..*cell.count(side) {
        let Some(p) = cell.occupant(side, i) else { continue };
        if p.position() < 0 {
            continue;
        }
        let mut weight = 0i32;
        if exe::match_player_is_marked_by(j, p) != 0 {
            count = count.wrapping_add(2);
            let v = exe::match_player_get_marking_rating(p) as i8 as i32 + p.moment_positioning() as i32 - base();
            let r = ftol(v as f64 * k);
            *out = (*out).wrapping_add(r as i16);
            weight = r.wrapping_add(r);
        } else if p.busy() >= 0 && exe::match_player_get_position(p) != 1 && (p.moment_positioning() != 0 || p.action() & 0x100 != 0) {
            count = count.wrapping_add(1);
            let v = p.moment_positioning() as i32 - base();
            weight = ftol(v as f64 * k / (p.busy() as i32 + 1) as f64);
            *out = (*out).wrapping_add(weight as i16);
        }
        if list != 0 && weight as i16 > 5 {
            if weight as i16 > v_melhor as i16 {
                if melhor != 0 {
                    segundo = melhor;
                    v_segundo = v_melhor;
                }
                melhor = p.addr();
                v_melhor = weight;
            } else if weight as i16 > v_segundo as i16 {
                segundo = p.addr();
                v_segundo = weight;
            }
        }
    }
    if list != 0 {
        if melhor != 0 {
            copy(list, melhor);
        }
        if segundo != 0 {
            copy(list, segundo);
        }
    }
    count
}

/// Sums into `*saida` the pressure on player `j` from the active opponents in his cell and returns how many weigh; with
/// `lista`, copies the two heaviest into it. Calls pressure_on_player_with with the game's list append.
pub(crate) unsafe extern "thiscall" fn pressure(m: usize, j: usize, out: *mut i16, list: usize) -> u8 {
    pressure_on_player_with(Engine(m), MatchPlayer(j), out, list, &mut |l, p| {
        exe::llist_add_tail(l, p, 0x1be);
    })
}

// Port of 0x68d0d0 (puts a copy of a block on the list, allocating): tape unit, for the copy
// Rust not to allocate again.
pub(crate) static LLIST_ADD_TAIL_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_68D0D0: Prologue = Prologue { address: 0x68d0d0, bytes: &[0x6a, 0xff, 0x68, 0x56, 0xcb, 0x95, 0x00] };

/// Gate for LLIST::add_tail (0x68d0d0): when recording, records it (by content for stack blocks in wrap-up, injury,
/// movement and pass comparisons), else just calls it. The copy's address goes back to who asked: a 0 is "no memory", and
/// `find_fixtures` shows a box for it.
pub(crate) unsafe extern "thiscall" fn gate_llist_add_tail(l: usize, p: usize, n: u32) -> usize {
    let o: unsafe extern "thiscall" fn(usize, usize, u32) -> usize = core::mem::transmute(LLIST_ADD_TAIL_TRAMPOLINE.load(Relaxed));
    if !is_recording() {
        return o(l, p, n);
    }
    let mut made = 0;
    if is_recording_wrap_up_calls() || is_recording_injury() || is_recording_move() || is_recording_pass() {
        // at close (and on injury) the block comes from the stack (different address in the Rust copy): checks the content
        call_recording_buffers(0x68d0d0, l, [0, n, 0, 0, 0], &[(p, n as usize)], &[], || {
            made = o(l, p, n);
            0
        });
        return made;
    }
    call_recording(FN_LLIST_ADD_TAIL, taped_pressure_list_addr(l, n), [p as u32, n, 0, 0, 0], || {
        made = o(l, p, n);
        0
    });
    made
}

/// `0x6bd930` (match_eng.cpp, `CM3_MATCH_ENGINE::period_completed`) with the calls that change the game injected
/// (commentary 0x6d6f70, standings `exe::cm3_match_engine_post_period_end_events`, summary `exe::cm3_match_engine_rebuild_team_match_stats`): closes the current period when the clock passes it
/// (half time, full time, extra time, penalties); returns the next state.
///
/// It closes the period of `engine::PERIOD_END` when the clock (`engine::CLOCK`) passes its end plus stoppage time (`engine::STOPPAGE_TIME`). With `engine::RESTART_TYPE` =
/// 5, nothing. Period 0 or 1: returns 4.
///
/// 0x1ef (1st half): writes the half-time score to the match (`engine::MATCH`: +0x45/+0x46), comments 0x20f1, recovers stamina
/// and moves to the 2nd half (returns 1).
///
/// 0x3de (2nd half): writes the score (+0x43/+0x44); by the match rule (+0x38: 2 second leg, 4, 0x4000; 1 and 0x20
/// decide by penalties 4 or 1 at `engine::SHOOTOUT_STATE`) and the aggregate (+0x4b, +0x4c), it ends (4, with the standings commented,
/// stamina ceiling and summary) or goes to extra time (comments 0x20f2, returns 2).
///
/// 0x483 (extra time, 1st half): with +0x1a8 it ends; otherwise comments 0x20f3 and moves to the 2nd (3). 0x528: writes
/// +0x47/+0x48 and ends, with penalties when the aggregate after extra time is level.
///
/// Unknown period: logs the error (0x944c9f) and returns 0, as when the clock has not passed.
pub(crate) unsafe fn period_completed_with(m: Engine, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) -> u8 {
    if m.restart_type() == restart::PENALTY {
        return 0;
    }
    let per = m.period_end() as i32;
    let passed = |end: i32| m.clock() as i32 > m.stoppage_time() as i32 + end;
    let t = Fixture(m.r#match());
    let tb = |o: usize| (t.addr() + o) as *mut i8;
    let commentator = m.commentator();
    let say = |c: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32, code: u32| {
        c(0x6d6f70, commentator, [code, m.addr() as u32, u32::MAX, 0, u32::MAX]);
    };
    let classificar = |c: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| {
        c(0x6be120, m.addr(), [0, 0, 0, 0, 0]);
        c(0x6be120, m.addr(), [1, 0, 0, 0, 0]);
    };
    let recuperar = |ceiling: u8| {
        for side in [0i8, 1] {
            for k in 0..20 {
                exe::match_player_recover_condition_at_break(m.player(side, k), ceiling);
            }
        }
    };
    let release_owner = || {
        let owner = m.ball_holder();
        if !owner.is_null() {
            exe::match_player_release_possession(owner);
        }
    };
    // possession at the restart: whoever did not kick off in the 1st half kicks off now
    let swap_out = || {
        let a = m.next_kickoff_side();
        m.set_restart_type(restart::KICK_OFF);
        m.set_kickoff_announced(0);
        m.set_possession_side(a);
        m.set_next_kickoff_side((a == 0) as i8);
    };
    match per {
        0x1ef => {
            if !passed(0x1ef) {
                return 0;
            }
            *tb(fixture::HOME_GOALS_HALF_TIME) = m.score();
            *tb(fixture::AWAY_GOALS_HALF_TIME) = m.score_side1();
            say(call, event::HALF_TIME_WHISTLE);
            m.set_clock(0x1ef);
            m.set_stoppage_time(0);
            call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [0x3de, 0, 0, 0, 0]);
            recuperar(0);
            m.set_period_end(period::SECOND_HALF_END);
            m.set_restart_type(restart::KICK_OFF);
            m.set_kickoff_announced(0);
            release_owner();
            swap_out();
            1
        }
        0x3de => {
            if !passed(0x3de) {
                return 0;
            }
            *tb(fixture::HOME_GOALS) = m.score();
            *tb(fixture::AWAY_GOALS) = m.score_side1();
            let rule = t.tie_rules();
            let cl = t.home_aggregate();
            let empate = || t.home_goals() as i32 + cl as i32 == t.away_aggregate() as i32 + t.away_goals() as i32;
            // ends with the standings narrated before (or after) closing the period
            let encerrar_antes = |c: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32| {
                m.set_restart_type(restart::KICK_OFF);
                m.set_kickoff_announced(0);
                m.set_period_end(period::OVER_IN_NORMAL_TIME);
                classificar(c);
                recuperar(1);
                c(0x6ce460, m.addr(), [0, 0, 0, 0, 0]);
                4
            };
            if rule & 2 == 0 {
                let decides = cl != -1 && rule & 4 == 0 && t.away_goals() != cl && empate();
                if !decides && rule & 1 != 0 && empate() {
                    m.set_shootout_state(shootout::PENALTIES_START);
                } else if !decides && rule & 0x20 != 0 && empate() {
                    m.set_shootout_state(shootout::YARD35_START);
                } else {
                    classificar(call);
                }
                m.set_restart_type(restart::KICK_OFF);
                m.set_kickoff_announced(0);
                recuperar(1);
                call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [0, 0, 0, 0, 0]);
                m.set_period_end(period::OVER_IN_NORMAL_TIME);
                return 4;
            }
            if cl == -1 {
                if t.home_goals() != t.away_goals() {
                    return encerrar_antes(call);
                }
                say(call, event::END_OF_NINETY_MINUTES);
                m.set_clock(0x3de);
                m.set_stoppage_time(0);
                m.set_period_end(period::EXTRA_TIME_FIRST_HALF_END);
                release_owner();
                call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [0x3de, 0, 0, 0, 0]);
                swap_out();
                return 2;
            }
            if !empate() {
                return encerrar_antes(call);
            }
            if rule & 4 == 0 && t.away_goals() != cl && rule & 0x4000 == 0 {
                return encerrar_antes(call);
            }
            say(call, event::END_OF_NINETY_MINUTES);
            m.set_clock(0x3de);
            m.set_stoppage_time(0);
            m.set_period_end(period::EXTRA_TIME_FIRST_HALF_END);
            call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [0x3de, 0, 0, 0, 0]);
            release_owner();
            swap_out();
            2
        }
        0x483 => {
            if m.golden_goal_scored() != 0 {
                *tb(fixture::HOME_GOALS_EXTRA_TIME) = m.score();
                *tb(fixture::AWAY_GOALS_EXTRA_TIME) = m.score_side1();
                m.set_restart_type(restart::KICK_OFF);
                m.set_kickoff_announced(0);
                m.set_period_end(period::OVER_AFTER_EXTRA_TIME);
                classificar(call);
                recuperar(1);
                call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [1, 0, 0, 0, 0]);
                return 4;
            }
            if !passed(0x483) {
                return 0;
            }
            say(call, event::HALF_TIME_EXTRA_TIME);
            m.set_clock(0x483);
            m.set_stoppage_time(0);
            m.set_period_end(period::EXTRA_TIME_END);
            m.set_restart_type(restart::KICK_OFF);
            m.set_kickoff_announced(0);
            release_owner();
            swap_out();
            3
        }
        0x528 => {
            if m.golden_goal_scored() == 0 && !passed(0x528) {
                return 0;
            }
            *tb(fixture::HOME_GOALS_EXTRA_TIME) = m.score();
            *tb(fixture::AWAY_GOALS_EXTRA_TIME) = m.score_side1();
            let cl = t.home_aggregate();
            let rule = t.tie_rules();
            let empate = || t.home_goals_extra_time() as i32 + cl as i32 == t.away_aggregate() as i32 + t.away_goals_extra_time() as i32;
            let penalties = if cl == -1 {
                rule & 0x21 != 0
            } else if rule & 0x4000 != 0 {
                empate() && t.away_goals_extra_time() == cl && rule & 0x21 != 0
            } else {
                empate() && rule & 0x21 != 0
            };
            let equal = t.home_goals_extra_time() as i32 - t.home_goals() as i32 == t.away_goals_extra_time() as i32 - t.away_goals() as i32;
            if rule & 1 != 0 && equal && penalties {
                m.set_shootout_state(shootout::PENALTIES_START);
            } else if rule & 0x20 != 0 && equal && penalties {
                m.set_shootout_state(shootout::YARD35_START);
            } else {
                classificar(call);
            }
            m.set_restart_type(restart::KICK_OFF);
            m.set_kickoff_announced(0);
            m.set_period_end(period::OVER_AFTER_EXTRA_TIME);
            recuperar(1);
            call(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS, m.addr(), [1, 0, 0, 0, 0]);
            4
        }
        0 | 1 => 4,
        _ => {
            let error: unsafe extern "C" fn(usize, usize, i32) = core::mem::transmute(FN_CRT_SPRINTF);
            error(0xde1f64, 0xa158f8, per);
            0
        }
    }
}

/// closes the period in `engine::PERIOD_END` when the clock (`engine::CLOCK`) passes its end plus stoppage (`engine::STOPPAGE_TIME`). 1st half: half-time
/// score into the fixture (`engine::MATCH` +0x45/+0x46), narrates 0x20f1, recovers stamina and moves to the 2nd (1). 2nd half:
/// by the fixture rule (+0x38) and aggregate (+0x4b/+0x4c), ends (4: standings `exe::cm3_match_engine_post_period_end_events`, stamina ceiling, summary
/// `exe::cm3_match_engine_rebuild_team_match_stats`; penalties in `engine::SHOOTOUT_STATE`) or goes to extra time (0x20f2, 2). Extra time: 0x20f3 and 2nd half (3), then ends.
/// Unknown period: logs the error (0x944c9f). Standings and summary become tape units when called directly by the
/// compared routine
/// Original: `period_completed` (0x6bd930, match_eng.cpp (`period_completed`), thiscall).
pub(crate) unsafe extern "thiscall" fn period_completed(m: usize) -> u8 {
    period_completed_with(Engine(m), &mut |rotina, this, a| {
        match rotina {
            0x6be120 => {
                let f: unsafe extern "thiscall" fn(usize, u32) = core::mem::transmute(FN_CM3_MATCH_ENGINE_POST_PERIOD_END_EVENTS);
                f(this, a[0]);
            }
            0x6ce460 => {
                let f: unsafe extern "thiscall" fn(usize, i16) = core::mem::transmute(FN_CM3_MATCH_ENGINE_REBUILD_TEAM_MATCH_STATS);
                f(this, a[0] as i16);
            }
            _ => add_match_event(this, [a[0], a[1], a[2], a[3], a[4], u32::MAX, 0]),
        }
        0
    })
}

/// { `exe::cm3_match_engine_move_ball_to_cell` } (ret 0x1c, match_eng.cpp) with the calls that touch the game injected (`shot_on_goal`, `shot_outcome` goal-line
/// actions, `exe::cm3_match_engine_ball_out_of_play` ball out): the ball deflects from (x, y).
///
/// It releases the ball from its holder, so nobody has it (`engine::POSSESSION_SIDE` = −1); `lado` −1 becomes random draw(2) = 0. Without
/// `dentro`, outside the central area and by random draw(4), it goes out for a throw-in (column 9 or −1) with the row ±
/// random draw(espalhar + 1); otherwise it lands at x and y ± random draw(espalhar + 1) (with `dentro`, until the row
/// is within 0..=11). Height (`engine::BALL_ROLL`) 1 + random draw(espalhar + 1), or 0 with no scatter; spin (`engine::BALL_DIRECTION`) from table
/// 0xb67c30 by the deflection (unchanged with no deflection); `engine::BALL_HEIGHT` = random draw(4); the ball stays in the square
/// and `lado` gets the possession count (`engine::POSSESSION_COUNTER`, the other loses 10).
///
/// With `cansa`, each player on the pitch without +0x105 adds random draw(2) to +0x2b (`exe::match_player_add_action_delay`) if random draw(3) is
/// zero. On the goal line (column 4, row −1 or 12) with `chutador`, by random draw(4): `shot_outcome` or `shot_on_goal` depending
/// on his side and the row; then, without `engine::RESTART_TYPE`, ball out (`exe::cm3_match_engine_ball_out_of_play`).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn deflect_ball_with(this: Engine, x: i8, y: i8, spread: i8, mut side: i8, inside: u8, cansa: u8, shooter: MatchPlayer, call: &mut dyn FnMut(usize, usize, [u32; 5]) -> u32) {
    let owner = this.ball_holder();
    if !owner.is_null() {
        exe::match_player_release_possession(owner);
    }
    this.set_ball_x(x);
    this.set_ball_y(y);
    if this.possession_side() != -1 {
        this.set_possession_side(-1);
    }
    if side == -1 {
        side = (random(2) == 0) as i8;
    }
    let n = spread as i32 + 1;
    let (tx, mut ty): (i8, i8);
    let bx = this.ball_x();
    if inside == 0 && !(2..=6).contains(&bx) && random(4) != 0 {
        tx = if bx >= 2 { 9 } else { -1 };
        let r = random(n) as i8;
        ty = this.ball_y().wrapping_sub(r).wrapping_add(random(n) as i8);
    } else {
        loop {
            let r = random(n) as i8;
            let x2 = this.ball_x().wrapping_sub(r).wrapping_add(random(n) as i8);
            let r = random(n) as i8;
            ty = this.ball_y().wrapping_sub(r).wrapping_add(random(n) as i8);
            if inside == 0 || (0..=11).contains(&ty) {
                tx = x2;
                break;
            }
        }
    }
    this.set_ball_roll(if spread == 0 { 0 } else { (random(n) + 1) as i8 });
    let dx = tx.wrapping_sub(this.ball_x());
    let dy = ty.wrapping_sub(this.ball_y());
    if dx != 0 || dy != 0 {
        let i = dy as isize + 24 * dx as isize;
        this.set_ball_direction(*((0xb67c30 + 2 * i) as *const u16));
    }
    this.set_ball_height(random(4) as i8);
    this.set_ball_x(tx);
    this.set_ball_y(ty);
    this.set_last_possession_side(side);
    if side != -1 {
        let my = (this.addr() as isize + (engine::POSSESSION_COUNTER as isize) + side as isize) as *mut i8;
        *my = (*my).wrapping_add(1);
        let other = (this.addr() as isize + (engine::POSSESSION_COUNTER as isize) + (side == 0) as isize) as *mut i8;
        if *other > 0 {
            *other = (*other).wrapping_sub(10);
        }
    }
    if cansa != 0 {
        for l in 0..2i8 {
            for k in 0..20 {
                let j = this.player(l, k);
                if j.position() >= 0 && j.moment_anticipation() == 0 && random(3) == 0 {
                    exe::match_player_add_action_delay(j, random(2) as u8);
                }
            }
        }
    }
    let bottom = !shooter.is_null() && this.ball_x() == 4 && matches!(this.ball_y(), -1 | 12);
    if bottom && random(4) != 0 {
        let d = shooter.side();
        let routine = if this.ball_y() == 12 { if d != 0 { 0x70c040 } else { 0x70a910 } } else if d == 0 { 0x70c040 } else { 0x70a910 };
        call(routine, shooter.addr(), [0x3f80_0000, 0, 0, 0, 0]);
        if this.restart_type() != restart::OPEN_PLAY {
            return;
        }
    }
    call(FN_CM3_MATCH_ENGINE_BALL_OUT_OF_PLAY, this.addr(), [side as u8 as u32, 0, 0, 0, 0]);
}

/// The ball deflects from cell (x, y): releases it, scatters it (or out for a throw-in), sets height, spin and
/// possession, optionally tires players, and handles goal-line cases and ball out of play; calls deflect_ball_with with
/// the game's real calls.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn deflect_ball(this: usize, x: i8, y: i8, spread: i8, side: i8, inside: u8, cansa: u8, shooter: usize) {
    deflect_ball_with(Engine(this), x, y, spread, side, inside, cansa, MatchPlayer(shooter), &mut |rotina, target, a| match rotina {
        0x6cd490 => {
            let f: unsafe extern "thiscall" fn(usize, u8) -> u8 = core::mem::transmute(FN_CM3_MATCH_ENGINE_BALL_OUT_OF_PLAY);
            f(target, a[0] as u8) as u32
        }
        _ => {
            let f: unsafe extern "thiscall" fn(usize, f32) = core::mem::transmute(rotina);
            f(target, f32::from_bits(a[0]));
            0
        }
    })
}

// Ports of 0x70a910 and 0x70c040 (plays on the byline, ~6 and 5 KB): tape units.

/// After a move: whether player j (or the ball holder) is past his side's defensive line (engine `engine::OFFSIDE_LINE_SIDE1` / `engine::OFFSIDE_LINE`).
pub(crate) unsafe fn is_past_defensive_line(engine: Engine, j: MatchPlayer) -> bool {
    if j == engine.ball_holder() {
        return true;
    }
    let y = j.cell_y();
    let d = if side_of_player(j) == 1 { engine.offside_line_side1().wrapping_sub(y) } else { y.wrapping_sub(engine.offside_line() as i8) };
    d >= 0
}

/// Lines the teams up for a set piece of side `engine::POSSESSION_SIDE`: counter `engine::SET_PIECES` + 54 × side;
/// releases the ball. Ball in the side's own area: formation (as `line_up_kickoff`) and whoever of the other side lands
/// on the spot moves one row. Otherwise: spot clamped to the grid, far (`engine::SET_PIECE_KIND` = 7) or near (−1),
/// base column 4 − draw + draw, base row 3/4 from the spot; near, everyone from the set-piece table (12 rows × 9
/// columns per position and kicking side); far, by role (`attacking_role` in attack: 1 deep, 2 middle; `defending_role`
/// in defence: 4 deep, 3 middle). Finally the taker (`exe::cm3_match_engine_pick_restart_taker`, type
/// `engine::RESTART_TYPE`) goes to the spot, takes the ball and aims (`exe::match_player_set_facing_direction`).
/// Details: counter `engine::SET_PIECES` + 54 × side goes up;
/// `engine::POSSESSION_SIDE` = -1; the ball is released (`release_ball`). Ball in the side's own area (row < 3 on side
/// 0, > 8 on side 1): each player goes to his formation cell (as `line_up_kickoff`), and whoever of the other side
/// lands on the ball's spot moves one row; on the kicking side, whoever passed the line goes back one
/// (`exe::match_player_drop_back_one_row`). Otherwise (spot clamped to 0..=8 × 0..=11): far from goal
/// (`engine::SET_PIECE_KIND` = 7) or near (-1); base column 4 - random(2) + random(2) and base row 3 (near) or 4 (far)
/// from the spot towards the goal. Near: everyone from the side's set-piece table (`engine::FORMATION_TABLE`, 12 rows
/// per column, 9 columns per position and kicking side). Far: by role: in attack (`attacking_role`) 1 goes deep and 2
/// to the middle, in defence (`defending_role`) 4 deep and 3 to the middle, the others from the table. Middle: x 4 ±
/// random, row 6 (side 1) or 5. Deep: x of the base column ± random and row 0..1 or 10..11 next to the attacked or
/// defended goal. Whoever passed the line goes back one (`exe::match_player_drop_back_one_row`). At the end the taker
/// (`exe::cm3_match_engine_pick_restart_taker` with type
/// `engine::RESTART_TYPE`) goes to the spot, takes the ball (`take_ball`) and aims
/// (`exe::match_player_set_facing_direction`, 4, 1 on side 1 or 10), with `set_ball_control(200)`. Everyone zeroes
/// +0x2b (`exe::match_player_set_action_delay`).
/// Original: `line_up_set_piece` (0x6c4820, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn line_up_set_piece(this: usize) {
    let this = Engine(this);
    let side_b = this.possession_side();
    let counter = (this.addr() as isize + (engine::SET_PIECES as isize) + 54 * side_b as isize) as *mut u8;
    *counter = (*counter).wrapping_add(1);
    this.set_possession_side(-1);
    if !this.ball_holder().is_null() {
        exe::match_player_release_possession(this.ball_holder());
    }
    let in_the_box = (side_b == 0 && this.ball_y() < 3) || (side_b == 1 && this.ball_y() > 8);
    if in_the_box {
        for l in 0..2i8 {
            let sai = side_b as i32 == l as i32;
            for k in 0..20 {
                let j = this.player(l, k).addr();
                let pos = read_i8(j + match_player::POSITION);
                if pos < 0 {
                    continue;
                }
                let table = read_usize(this.addr() + (0xf56e + 4 * (read_i8(j + match_player::SIDE) == 1) as usize));
                let home = *((table + pos as usize * 0xd8 + 0xa2) as *const u8);
                let x = (home & 0xf) as i8;
                let mut y = (home >> 4) as i8;
                if x == this.ball_x() && y == this.ball_y() && !sai {
                    y = if side_b == 0 {
                        if y < 11 { y + 1 } else { y - 1 }
                    } else if y <= 0 {
                        y + 1
                    } else {
                        y - 1
                    };
                }
                move_to_cell(MatchPlayer(j), x, y);
                exe::cm3_match_engine_update_offside_lines(this);
                if is_past_defensive_line(this, MatchPlayer(j)) && sai {
                    exe::match_player_drop_back_one_row(j, 1);
                }
                exe::match_player_set_action_delay(j, 0);
            }
        }
    } else {
        if this.ball_y() >= 12 {
            this.set_ball_y(11);
        } else if this.ball_y() < 0 {
            this.set_ball_y(0);
        }
        if this.ball_x() >= 9 {
            this.set_ball_x(8);
        } else if this.ball_x() < 0 {
            this.set_ball_x(0);
        }
        let mark = this.ball_y();
        let far = if side_b == 0 { mark > 6 } else { mark < 5 };
        this.set_set_piece_kind(if far { 7 } else { -1 });
        let s1 = random(2) as i8;
        let column = 4i8.wrapping_sub(s1).wrapping_add(random(2) as i8);
        let step_towards = if far { 4 } else { 3 };
        let bruta = if side_b == 0 { mark.wrapping_add(step_towards) } else { mark.wrapping_sub(step_towards) };
        let row = if bruta >= 12 { 11 } else if bruta < 0 { 0 } else { bruta };
        for l in 0..2i8 {
            let sai = side_b as i32 == l as i32;
            for k in 0..20 {
                let j = this.player(l, k).addr();
                let pos = read_i8(j + match_player::POSITION);
                if pos < 0 {
                    continue;
                }
                let of_table = || {
                    let t = read_usize(this.addr() + (0xf56e + 4 * l as usize));
                    let c = *((t as isize + 12 * ((sai as isize + 2 * pos as isize) * 9 + column as isize) + row as isize) as *const u8);
                    ((c & 0xf) as i8, (c >> 4) as i8)
                };
                let (x, y) = if this.set_piece_kind() <= 0 {
                    of_table()
                } else {
                    let (r, fundo, meio) = if sai { (exe::match_player_get_attacking_set_piece_role(j), 1, 2) } else { (exe::match_player_get_defending_set_piece_role(j), 4, 3) };
                    if r == meio {
                        let s1 = random(2) as i8;
                        (4i8.wrapping_sub(s1).wrapping_add(random(2) as i8), if l == 1 { 6 } else { 5 })
                    } else if r == fundo {
                        let s1 = random(2) as i8;
                        let x = column.wrapping_sub(s1).wrapping_add(random(2) as i8);
                        let s3 = random(2) as i8;
                        // by the top goal (row 11) whoever defends side 1 or attacks with side 0
                        (x, if (l == 1) != sai { 11 - s3 } else { s3 })
                    } else {
                        of_table()
                    }
                };
                // off the pitch the original closes the game; `move_to` takes the nearest square (`on_the_pitch`)
                move_to_cell(MatchPlayer(j), x, y);
                exe::cm3_match_engine_update_offside_lines(this);
                if is_past_defensive_line(this, MatchPlayer(j)) {
                    exe::match_player_drop_back_one_row(j, 1);
                }
                exe::match_player_set_action_delay(j, 0);
            }
        }
    }
    let who = MatchPlayer(exe::cm3_match_engine_pick_restart_taker(this, side_b, this.restart_type(), 0));
    if who.is_null() {
        return leave_to_quick_simulation(this, side_b);
    }
    this.set_ball_height(ball_height::ON_GROUND);
    move_to_cell(who, this.ball_x(), this.ball_y());
    exe::match_player_take_possession(who);
    exe::match_player_set_facing_direction(who, this.ball_x(), this.ball_y(), 4, if side_b != 0 { 1 } else { 10 });
    who.set_ball_control((200) as i16);
}

/// who kicks off (`engine::GOALKEEPER` side 0, centre 4, 0; `engine::GOALKEEPER_SIDE1` side 1, centre 4, 11); releases
/// the ball (`release_ball`); every player on the pitch goes to his formation cell (table `engine::FORMATION_TABLE` of
/// the direction, byte +0xa2 of the position: x in the low nibble, y in the high one), the defensive lines are redone
/// (`defensive_lines`) and, on the kicking-off side, whoever crossed the line steps back one row
/// (`exe::match_player_drop_back_one_row`); +0x2b is cleared; finally the kicker goes to the centre and takes the ball
/// (`take_ball`), `set_ball_control(200)`, `set_facing(180)` off row 0. Without him: everything up to the lining up,
/// then the error box (`match_eng.cpp 9761`) and byte +0 of the engine = 1 in place of the kick off. Compared
/// with `lado_a_lado` over the engine from 0x1a0, the grid, the 40 players and the 0xf56e pointers
/// Original: `line_up_kickoff` (0x6c4ec0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn line_up_kickoff(this: usize) {
    let this = Engine(this);
    let side_ball = this.possession_side();
    let who = MatchPlayer(if side_ball == 0 { this.goalkeeper() } else { this.goalkeeper_side1() });
    if side_ball == 0 {
        this.set_ball_x(4);
        this.set_ball_y(0);
    } else if side_ball == 1 {
        this.set_ball_x(4);
        this.set_ball_y(11);
    }
    if !this.ball_holder().is_null() {
        exe::match_player_release_possession(this.ball_holder());
    }
    for l in 0..2i8 {
        let sai_jogando = side_ball as i32 == l as i32;
        for k in 0..20 {
            let j = this.player(l, k);
            let pos = j.position();
            if pos < 0 {
                continue;
            }
            let table = read_usize(this.addr() + (0xf56e + 4 * (j.side() == 1) as usize));
            let home = read_u8(table + pos as usize * 0xd8 + 0xa2);
            move_to_cell(j, (home & 0xf) as i8, (home >> 4) as i8);
            exe::cm3_match_engine_update_offside_lines(this);
            if is_past_defensive_line(this, j) && sai_jogando {
                exe::match_player_drop_back_one_row(j, 1);
            }
            exe::match_player_set_action_delay(j, 0);
        }
    }
    if who.is_null() {
        show_error_at(0xa15884, 0x2621); // match_eng.cpp
        write_u8(this.addr(), 1);
        return;
    }
    this.set_ball_height(ball_height::ON_GROUND);
    move_to_cell(who, this.ball_x(), this.ball_y());
    exe::match_player_take_possession(who);
    who.set_ball_control((200) as i16);
    who.set_facing((if this.ball_y() != 0 { 0xb4 } else { 0 }) as i16);
}

/// 0x6cc540 (ret 0x18, match_eng.cpp) with the search (`exe::cm3_match_engine_try_cell_shot_block` in mode 1) injected: does anyone intercept on the path
/// from (x, y) to the goal centre (x 4; y 11 with `gol` = 1, otherwise 0)?
///
/// The cells are walked Bresenham-style, from the starting one to the goal's; in each one it draws at random (2) the
/// side that tries first and searches both (table distance from the start, or 1000).
///
/// Returns the first non-zero code; 0 on leaving the grid or arriving. The engine's `engine::SHOT_BLOCKER` is zeroed at the start.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn find_interception_with(this: Engine, x: i8, y: i8, a3: u32, goal: i8, a5: u32, a6: u32, procurar: &mut dyn FnMut(i8, usize, u32, u32, u32, u32) -> u8) -> u8 {
    this.set_shot_blocker(0);
    let target: i8 = if goal == 1 { 11 } else { 0 };
    let dx = (4 - x as i32).abs() as i8;
    let dy = (target as i32 - y as i32).abs() as i8;
    if dx == 0 && dy == 0 {
        return 0;
    }
    // Some(code) ends (0 outside the grid); None moves on to the next cell
    let mut home = |cx: i8, cy: i8| -> Option<u8> {
        if !(0..=8).contains(&cx) || !(0..=11).contains(&cy) {
            return Some(0);
        }
        let group = this.cell(cx as i8, cy as i8).addr();
        let v = grid_distance_or_1000(cx as i32 - x as i32, cy as i32 - y as i32).to_bits();
        let moeda = random(2) as i8;
        for side in [moeda, (moeda == 0) as i8] {
            let r = procurar(side, group, v, a3, a5, a6);
            if r != 0 {
                return Some(r);
            }
        }
        None
    };
    let (mut cx, mut cy, mut erro) = (x, y, 0i8);
    if dx >= dy {
        let step_towards: i8 = if target as i32 - y as i32 >= 0 { 1 } else { -1 };
        let sobe = x < 4;
        loop {
            if erro >= dx {
                erro = erro.wrapping_sub(dx);
                cy = cy.wrapping_add(step_towards);
            }
            if let Some(r) = home(cx, cy) {
                return r;
            }
            erro = erro.wrapping_add(dy);
            cx = cx.wrapping_add(if sobe { 1 } else { -1 });
            if (sobe && cx > 4) || (!sobe && cx < 4) {
                return 0;
            }
        }
    }
    let step_towards: i8 = if 4 - x as i32 >= 0 { 1 } else { -1 };
    let sobe = y < target;
    loop {
        if erro >= dy {
            erro = erro.wrapping_sub(dy);
            cx = cx.wrapping_add(step_towards);
        }
        if let Some(r) = home(cx, cy) {
            return r;
        }
        erro = erro.wrapping_add(dx);
        cy = cy.wrapping_add(if sobe { 1 } else { -1 });
        if (sobe && cy > target) || (!sobe && cy < target) {
            return 0;
        }
    }
}

/// Does anyone intercept on the path from (x, y) to the goal centre (`gol` picks which goal)? Walks the cells
/// Bresenham-style trying both sides; returns the first non-zero code, else 0. Calls find_interception_with with the
/// game's shot-block search.
pub(crate) unsafe extern "thiscall" fn intercept(this: usize, x: i8, y: i8, a3: u32, goal: i8, a5: u32, a6: u32) -> u8 {
    find_interception_with(Engine(this), x, y, a3, goal, a5, a6, &mut |side, group, v, a3, a5, a6| exe::cm3_match_engine_try_cell_shot_block(this, side, group, v, a3, 1, a5, a6))
}

/// `exe::cm3_match_engine_try_cell_shot_block` with the play (`exe::match_player_try_block_shot` try_block_shot) injected: walks the side's list in the cell group; mode 2 counts,
/// else each able player tries; on 1 or 2 stores him in engine `engine::SHOT_BLOCKER` and returns the code.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn try_side_block_with(this: Engine, side: i8, group: usize, a3: u32, a4: u32, mode: u8, a6: u32, a7: u32, play: &mut dyn FnMut(usize, [u32; 4]) -> u8) -> u8 {
    let cell = GridCell(group);
    let mut n = 0u8;
    let mut k = 0;
    while k < *cell.count(side) {
        let Some(p) = cell.occupant(side, k) else {
            k += 1;
            continue;
        };
        if p.busy() <= 1 && p.position() >= 0 {
            if mode == 2 {
                n = n.wrapping_add(1);
            } else {
                match play(p.addr(), [a4, a3, a6, a7]) as i8 {
                    1 => {
                        p.set_balls_contested((p.balls_contested()).wrapping_add(1));
                        this.set_shot_blocker(p.addr());
                        return 1;
                    }
                    2 => {
                        this.set_shot_blocker(p.addr());
                        return 2;
                    }
                    _ => {}
                }
            }
        }
        k += 1;
    }
    n
}

/// Hook entry for `exe::cm3_match_engine_try_cell_shot_block` (try_side_block_with with try_block_shot `exe::match_player_try_block_shot` as the play): walks the side's players in
/// the cell group; mode 2 only counts, otherwise each able player tries to block and on 1 or 2 is stored in engine
/// `engine::SHOT_BLOCKER` and the code is returned.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn look_for_play(this: usize, side: i8, group: usize, a3: u32, a4: u32, mode: u8, a6: u32, a7: u32) -> u8 {
    try_side_block_with(Engine(this), side, group, a3, a4, mode, a6, a7, &mut |p, a| exe::match_player_try_block_shot(p, a[0], a[1], a[2], a[3]))
}

// Tape of calls with side effects (0x70dfd0 the move, 0x6f09f0 the repositioning, 0x6f46b0 the
// movement). In the comparison of a ported routine that calls them, each call of the original is recorded
// with the answer and the regions requested by the comparer as they ended up; the Rust copy checks the
// sequence and rewrites those regions instead of calling again.
pub(crate) type TapeCall = (usize, usize, [u32; 5], u32, crate::comparison::MemorySnapshot, crate::comparison::MemorySnapshot, (Vec<u8>, Vec<u8>)); // (routine, this, arguments, return value, before, after, (bytes of the input vectors, of the output))
#[allow(clippy::type_complexity)]
pub(crate) static CALL_TAPE: std::sync::Mutex<Option<(Vec<(usize, usize)>, Vec<TapeCall>)>> = std::sync::Mutex::new(None);

/// Locks and returns the global call tape (recorded regions and calls), recovering from poisoning.
pub(crate) fn tape_lock() -> std::sync::MutexGuard<'static, Option<(Vec<(usize, usize)>, Vec<TapeCall>)>> {
    CALL_TAPE.lock().unwrap_or_else(|e| e.into_inner())
}

/// True when a recording tape is open.
pub(crate) fn is_recording() -> bool {
    tape_lock().is_some()
}

/// True when a recording (tape) is open and we are at its top level, outside any recorded unit currently running.
///
/// Then the routine is called directly by the one being compared and goes into the tape (or just passes through).
/// Inside a unit, it can be compared on its own (the outer tape is kept aside).
pub(crate) fn is_recording_top_level() -> bool {
    is_recording() && RECORDABLE_DEPTH.load(std::sync::atomic::Ordering::Relaxed) == 0
}

/// Quantas chamadas gravaveis estao em andamento: so as de fora (profundidade 0) entram na fita;
/// as que uma delas faz por dentro (`exe::match_player_try_block_shot` e `player_move` movem jogadores) ja estao na foto.
pub(crate) static RECORDABLE_DEPTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Runs a recordable call and, at top level, pushes it on the open tape with memory snapshots before and after (random
/// draws inside paused from the trace).
pub(crate) unsafe fn call_recording(routine: usize, this: usize, a: [u32; 5], call: impl FnOnce() -> u32) -> u32 {
    use std::sync::atomic::Ordering::Relaxed;
    let level = RECORDABLE_DEPTH.fetch_add(1, Relaxed);
    // the state before the call: the Rust replica must reach it (what the routine wrote before
    // call, like the action at +0x198, would be erased by the later snapshot)
    let before = if level == 0 { tape_lock().as_ref().map(|(reg, _)| crate::comparison::MemorySnapshot::read(reg)) } else { None };
    // the random rolls inside the unit do not enter the original’s trace (see `pausar_rastro`)
    let r = if before.is_some() { crate::rng::pause_trace(call) } else { call() };
    RECORDABLE_DEPTH.fetch_sub(1, Relaxed);
    if let Some(before) = before {
        push_tape_call(routine, this, a, r, before, (Vec::new(), Vec::new()));
    }
    r
}

/// Pushes one call (routine, this, args, result, memory before/after, buffers) on the open tape.
pub(crate) unsafe fn push_tape_call(routine: usize, this: usize, a: [u32; 5], r: u32, before: crate::comparison::MemorySnapshot, vetores: (Vec<u8>, Vec<u8>)) {
    if let Some((reg, f)) = tape_lock().as_mut() {
        let after = crate::comparison::MemorySnapshot::read(reg);
        f.push((routine, this, a, r, before, after, vetores));
    }
}

/// Concatenates the bytes of the (address, size) buffers, skipping null addresses.
pub(crate) unsafe fn read_buffers(v: &[(usize, usize)]) -> Vec<u8> {
    let mut b = Vec::new();
    for &(a, n) in v {
        if a != 0 {
            b.extend_from_slice(core::slice::from_raw_parts(a as *const u8, n));
        }
    }
    b
}

/// Writes consecutive bytes back into the (address, size) buffers, skipping null addresses.
pub(crate) unsafe fn write_buffers(v: &[(usize, usize)], bytes: &[u8]) {
    let mut k = 0;
    for &(a, n) in v {
        if a != 0 && k + n <= bytes.len() {
            core::ptr::copy_nonoverlapping(bytes.as_ptr().add(k), a as *mut u8, n);
            k += n;
        }
    }
}

/// Like `call_recording`, for a unit that reads and writes buffers by pointer (on the caller's stack, outside the
/// regions): records the bytes of the `entradas` (inputs) before and of the `saidas` (outputs) after.
///
/// The Rust copy requests its own (`request_buffers`) before calling: the inputs are checked and the outputs written.
pub(crate) unsafe fn call_recording_buffers(routine: usize, this: usize, a: [u32; 5], entries: &[(usize, usize)], outs: &[(usize, usize)], call: impl FnOnce() -> u32) -> u32 {
    use std::sync::atomic::Ordering::Relaxed;
    let level = RECORDABLE_DEPTH.fetch_add(1, Relaxed);
    let before = if level == 0 { tape_lock().as_ref().map(|(reg, _)| crate::comparison::MemorySnapshot::read(reg)) } else { None };
    let ent = if before.is_some() { read_buffers(entries) } else { Vec::new() };
    let r = if before.is_some() { crate::rng::pause_trace(call) } else { call() };
    RECORDABLE_DEPTH.fetch_sub(1, Relaxed);
    if let Some(before) = before {
        let sai = read_buffers(outs);
        push_tape_call(routine, this, a, r, before, (ent, sai));
    }
    r
}

/// Os vetores da proxima unidade pedida pela copia Rust: (entradas, saidas).
#[allow(clippy::type_complexity)]
#[allow(clippy::type_complexity)]
static REQUESTED_BUFFERS: std::sync::Mutex<Option<(Vec<(usize, usize)>, Vec<(usize, usize)>)>> = std::sync::Mutex::new(None);

thread_local! {
    // performance (branch desempenho): a match played on another thread asks for its buffers on its own
    #[allow(clippy::type_complexity)]
    static TASK_REQUESTED_BUFFERS: &'static std::sync::Mutex<Option<(Vec<(usize, usize)>, Vec<(usize, usize)>)>> =
        Box::leak(Box::new(std::sync::Mutex::new(None)));
}

/// The buffers the Rust copy asked for (REQUESTED_BUFFERS): this thread's on a thread playing a match of its own.
#[allow(clippy::type_complexity)]
pub(crate) fn requested_buffers() -> std::sync::MutexGuard<'static, Option<(Vec<(usize, usize)>, Vec<(usize, usize)>)>> {
    let m: &'static std::sync::Mutex<_> = if crate::parallel::in_task() { TASK_REQUESTED_BUFFERS.with(|m| *m) } else { &REQUESTED_BUFFERS };
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stores the input and output buffers the Rust copy asks for before its recorded call (REQUESTED_BUFFERS).
pub(crate) fn request_buffers(entries: &[(usize, usize)], outs: &[(usize, usize)]) {
    *requested_buffers() = Some((entries.to_vec(), outs.to_vec()));
}

/// Runs the original routine recording the calls and the Rust copy replaying them (`reproduzir`).
///
/// Returns both responses, whether the regions came out equal and whether the call sequence matched.
///
/// What diverged in the last tape comparison (recorded call vs requested call, different regions), for the divergence
/// message. It is only built when there is a difference.
pub(crate) static TAPE_DETAIL: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Returns a copy of the last tape comparison's detail text (TAPE_DETAIL).
pub(crate) fn tape_detail() -> String {
    TAPE_DETAIL.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// Port of 0x70dfd0 (the move, 7 KB: narrates, rolls random numbers and changes the engine and the player).
pub(crate) static TRY_BLOCK_SHOT_TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
pub(crate) const PROLOGUE_70DFD0: Prologue = Prologue { address: 0x70dfd0, bytes: &[0x81, 0xec, 0x20, 0x02, 0x00, 0x00] };

/// Gate for MATCH_PLAYER::try_block_shot (`exe::match_player_try_block_shot`): runs its comparer, as a recorded unit when a tape is open.
pub(crate) unsafe extern "thiscall" fn gate_try_block_shot(p: usize, a1: u32, a2: u32, a3: u32, a4: u32) -> u8 {
    let rodar = || {
        let f: unsafe extern "thiscall" fn(usize, u32, u32, u32, u32) -> u8 = core::mem::transmute(TRY_BLOCK_SHOT_TRAMPOLINE.load(Relaxed));
        f(p, a1, a2, a3, a4) as u32
    };
    // the comparison of 0x70dfd0 (129th batch): its hook and this port. The comparisons of those who
    // calls (0x6cd3d0) record it as a unit: the comparison runs inside the unit (nested)
    let comparar = || compare_play(MatchPlayer(p), a1, a2, a3, a4, &rodar) as u32;
    if is_recording() {
        return call_recording(FN_MATCH_PLAYER_TRY_BLOCK_SHOT, p, [a1, a2, a3, a4, 0], comparar) as u8;
    }
    comparar() as u8
}

// Port of 0x6f09f0 (repositions the player, 13 KB, draws and changes everything around it).

/// `exe::match_player_try_block_shot` recebe os quatro argumentos inteiros.
pub(crate) const ARG_MASK_70DFD0: [u32; 5] = [u32::MAX, u32::MAX, u32::MAX, u32::MAX, 0];
/// `player_move` e 0x6f46b0 leem x e y como bytes (o resto do registro empilhado e lixo).
pub(crate) const XY_ARG_MASK: [u32; 5] = [0xff, 0xff, u32::MAX, u32::MAX, u32::MAX];

/// Computes a side's strength (word `engine::SIDE_STRENGTH` + 2 x side of the match engine, also clearing the side byte +0xaf): sums
/// each active player's influence score, -500 for duplicated formation positions, and penalties when a player with a
/// contract flag, high reputation and lucky rolls underperforms (triple for the tactics' designated player); finally
/// recomputes each active player's ratings.
pub(crate) unsafe extern "thiscall" fn side_strength(this: usize, side: i8) {
    let this = Engine(this);
    let l = side as isize;
    let strength = (this.addr() as isize + (engine::SIDE_STRENGTH as isize) + 2 * l) as *mut i16;
    let sum = move |v: i32| *strength = (*strength).wrapping_add(v as i16);
    *strength = 0;
    *((this.addr() as isize + (engine::SIDE_OUT_OF_POSITION as isize) + l) as *mut u8) = 0;
    let rating: unsafe extern "thiscall" fn(usize) -> i32 = core::mem::transmute(FN_MATCH_PLAYER_CALC_INFLUENCE_SCORE);
    let rating = |j: usize| rating(j) as i8 as i32;
    let designated = || {
        let t = Fixture(this.r#match());
        let (c, fl) = if side != 0 { (t.away_club(), (t.away_side_mark() == 0) as u32) } else { (t.home_club(), ((t.home_side_mark() as i8) == 0) as u32) };
        let k = exe::tactics_find_captain_slot(*(G_TACTICS as *const usize), c, fl, 0) as i32;
        this.player(side, k as usize).addr()
    };
    let mut mask = 0u32;
    for k in 0..20usize {
        let j = this.player(side, k).addr();
        if read_i8(j + match_player::POSITION) < 0 {
            continue;
        }
        let bt = exe::formation_position_to_shape_bit((exe::match_player_get_position(j) as u32) as i16);
        if mask & bt != 0 {
            sum(-500);
        }
        mask = mask.wrapping_add(bt);
        let person = Staff(*((j + match_player::STAFF) as *const usize));
        let main = exe::contract_manager_get_contract(*(G_CONTRACT_MANAGER as *const usize), person);
        *(G_CONTRACT_LOOKUP_RESULT as *mut usize) = main;
        let club = Club(if main == 0 { 0 } else { (*(G_CLUB_TABLE as *const usize)).wrapping_add((*((main + 4) as *const i32) as usize).wrapping_mul(club::SIZE)) });
        let c = exe::contract_manager_get_contract_for_club(*(G_CONTRACT_MANAGER as *const usize), person, club);
        if c != 0 && !club.is_null() {
            let sheet = PlayerSheet(*((j + match_player::PLAYER) as *const usize));
            if (sheet.leadership() as i32) > random(20)
                && (sheet.current_reputation() as i32) > random(7000)
                && (person.professionalism() as i32) < random(6)
                && sheet.current_reputation() > (club.reputation()).wrapping_sub(750)
                && core::ptr::read_unaligned((c + contract::GRIEVANCES) as *const u32) & 0x17a0b != 0
            {
                if j == designated() {
                    sum(-3 * rating(j));
                } else if random(person.professionalism() as i32) == 0 {
                    sum(-2 * rating(j));
                } else {
                    sum(-rating(j));
                }
            }
        }
        if j != designated() {
            sum(rating(j));
        }
    }
    for k in 0..20usize {
        let j = this.player(side, k).addr();
        if read_i8(j + match_player::POSITION) >= 0 {
            exe::match_player_calc_ratings(j, 1);
        }
    }
}

/// returns the node's +0 and advances to its +6
/// Original: `next_list_item` (0x68d1b0, cursor at +0xa (unaligned), thiscall).
pub(crate) unsafe extern "thiscall" fn next_list_item(this: usize) -> u32 {
    let in_the = read_usize(this + llist::CURSOR);
    if in_the == 0 {
        return 0;
    }
    write_usize(this + llist::CURSOR, read_usize(in_the + 6));
    read_u32(in_the)
}

/// Returns the signed word +0xc of the person `id`'s 31-byte injury record in the array [this]; 0 when the id is beyond
/// the person count (0xae2364).
pub(crate) unsafe extern "thiscall" fn word_0c(this: usize, id: i32) -> i32 {
    if id >= read_i32(G_STAFF_COUNT) {
        return 0;
    }
    read_i16(read_usize(this).wrapping_add((id as usize).wrapping_mul(31)).wrapping_add(0xc)) as i32
}

/// Returns `v` with the units digit of its low word removed (v - w % 10) when that signed word is below 1000, else `v`
/// unchanged: the round code without its variant.
pub(crate) unsafe extern "C" fn round_below_1000(v: i32) -> i32 {
    let w = v as i16;
    v.wrapping_sub(if w < 1000 { w as i32 % 10 } else { 0 })
}

/// Is the nation (id at +0) one of the six special pseudo-nations used for club competitions (B internationals,
/// reserves, under-21 internationals, Spanish lower division, French CFA, French lower division)? Returns 1 or 0.
pub(crate) unsafe extern "stdcall" fn group_nation(nation: usize) -> u32 {
    if nation == 0 {
        return 0;
    }
    let id = read_u32(nation);
    [KEY_CLUB_COMP_B_INTERNATIONAL, KEY_CLUB_COMP_RESERVE, KEY_CLUB_COMP_UNDER_21_INTERNATIONAL, KEY_CLUB_COMP_SPANISH_LOWER_DIVISION, KEY_CLUB_COMP_FRENCH_CFA, KEY_CLUB_COMP_FRENCH_LOWER_DIVISION].iter().any(|&a| read_u32(a) == id) as u32
}

/// Counts how many active players of the opposing side man-mark `alvo` (`designated_marked`).
pub(crate) unsafe extern "thiscall" fn how_many_mark(this: usize, target: usize) -> u8 {
    let other = (side_of_player(MatchPlayer(target)) == 0) as i8;
    (0..20).filter(|&k| {
        let j = Engine(this).player(other, k);
        j.position() >= 0 && exe::match_player_find_man_marking_target(j) == target
    }).count() as u8
}

/// Returns the first active player of the opposing side who man-marks `alvo`, or 0.
pub(crate) unsafe extern "thiscall" fn who_marks(this: usize, target: usize) -> usize {
    let other = (side_of_player(MatchPlayer(target)) == 0) as i8;
    for k in 0..20 {
        let j = Engine(this).player(other, k);
        if j.position() >= 0 && exe::match_player_find_man_marking_target(j) == target {
            return j.addr();
        }
    }
    0
}

/// Smallest table distance from an active player of a side (excluding position bit 1) to (x, y), starting at 5000; 0 if
/// one is on it.
pub(crate) unsafe fn nearest_active_distance(m: Engine, side: usize, x: i8, y: i8) -> f32 {
    let mut smaller = 5000.0f32;
    for k in 0..20 {
        let q = m.player(side as i8, k);
        if q.position() < 0 || player_table(q.addr()) & 1 != 0 {
            continue;
        }
        let d = distance_to_point(q.addr(), x, y);
        if d as f64 == read_f64(rdata::F64_0) || d.is_nan() {
            return 0.0;
        }
        if d < smaller || d.is_nan() {
            smaller = d;
        }
    }
    smaller
}

/// Chooses the teammate and the kind of ball (pass, cross, long ball, one-two...) for the ball holder (`engine::BALL_HOLDER`) from
/// cell (bx, by): scores each active teammate on space, formation role, offside line (`engine::OFFSIDE_LINE`/`engine::OFFSIDE_LINE_SIDE1`), pressure,
/// tactical instructions, the manager's playmaker and personal likes/dislikes, then picks the ball type by distance (or
/// tests `pedido`), keeping the best score above `*melhor`. Writes the type, whether the target moves and the target
/// cell; returns the teammate or 0.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn choose_teammate(
    m: usize,
    bx: i8,
    by: i8,
    kind_out: *mut i8,
    moveu_out: *mut u8,
    x_out: *mut i8,
    y_out: *mut i8,
    best: *mut i32,
    request: i8,
) -> usize {
    let m = Engine(m);
    type F1 = unsafe extern "thiscall" fn(usize) -> u8;
    let t = |a: usize| core::mem::transmute::<usize, F1>(a);

    let mut res = 0usize;
    m.set_restart_type(restart::OPEN_PLAY);
    let c = m.ball_holder();
    let mut factor_nation = f32::from_bits(0x3e4ccccd);
    let nation = c.staff().nation().addr();
    if nation != 0 {
        let id = read_u32(nation);
        let g = |a: usize| read_u32(a) == id;
        if g(KEY_NATION_ENGLAND) || g(KEY_NATION_SCOTLAND) || g(KEY_NATION_WALES) || g(KEY_NATION_NORTHERN_IRELAND) || g(KEY_NATION_REPUBLIC_OF_IRELAND) || g(KEY_NATION_NORWAY) {
            factor_nation = 1.0;
        } else if g(KEY_NATION_SWEDEN) || g(KEY_NATION_DENMARK) || g(KEY_NATION_GERMANY) {
            factor_nation = f32::from_bits(0x3f19999a);
        }
    }
    let r1 = random(500);
    let base = (c.space_on_ball() as i32 - 1000) * 3 - r1;
    *best = base.wrapping_add(random(500));
    if t(0x70dfa0)(c.addr()) == 0 && closest_to_goal(m.addr(), c.addr()) == 1 && t(0x6f4650)(c.addr()) != 0 {
        return 0;
    }
    let ls = m.possession_side();
    let in_the_box = |x: i8, y: i8, s: i8| (2..=6).contains(&x) && if s == 0 { (10..=11).contains(&y) } else { (0..=1).contains(&y) };
    let area_attacked = in_the_box(bx, by, ls); // [0x17]
    let area_defended = in_the_box(bx, by, if ls == 1 { 0 } else { 1 }); // [0x16]
    let adv = (ls == 0) as usize;
    let d_ball = nearest_active_distance(m, adv, c.cell_x(), c.cell_y());
    let role_of = |q: MatchPlayer| -> u16 {
        let pos = q.position();
        if (0..=10).contains(&pos) {
            read_u16(read_usize(m.addr() + engine::POSITION_TABLE + 4 * side_of_player(q) as usize) + 2 * pos as usize)
        } else {
            0
        }
    };
    let pf = |x: i32| ftol(x as f64);
    let _ = pf;
    for k in 0..20usize {
        let p = m.player(ls, k);
        if p.position() < 0 || p == c {
            continue;
        }
        if role_of(c) == 1 && ((ls == 0 && by > p.cell_y()) || (ls == 1 && by < p.cell_y())) {
            continue;
        }
        let (px, py) = (p.cell_x(), p.cell_y());
        let mut d58 = nearest_active_distance(m, adv, px, py);
        let mut s74 = 0u8;
        if request != 0x36 && request != 0x37 && exe::match_player_is_cell_in_view(c, px, py, 1, d_ball, d58, &mut s74) == 0 {
            continue;
        }
        let role = role_of(p);
        let mut v34 = ftol(read_f32(rdata::F32_5000) as f64 - d58 as f64 * d58 as f64 * read_f32(rdata::F32_NEG_50) as f64);
        if t(0x70df40)(p.addr()) != 0 {
            v34 = v34.wrapping_sub(1500);
        } else if t(0x70dfa0)(p.addr()) != 0 {
            let bottom = if ls == 0 { py < 3 } else { py > 8 };
            v34 = v34.wrapping_add(if bottom { 10000 } else { 3000 });
        }
        let mut v1c: i32 = if role == 1 {
            0
        } else {
            ftol((p.stamina() as f64 + p.match_rating() as f64 - read_f32(rdata::F32_15000) as f64) * read_f32(rdata::F32_0_25) as f64)
        };
        if t(0x70dfa0)(p.addr()) == 0 {
            let mp = closest_to_goal(m.addr(), p.addr());
            let step_towards = match mp {
                1 => 2000,
                2 => 4000,
                _ => 0,
            };
            if step_towards != 0 {
                v34 = v34.wrapping_sub(step_towards);
                v1c = v1c.wrapping_add(step_towards);
                if (exe::match_player_get_instructions(c) >> 32) & 1 != 0 {
                    v1c = v1c.wrapping_add(step_towards);
                    v34 = v34.wrapping_sub(step_towards);
                }
            } else if (exe::match_player_get_instructions(c) >> 32) & 1 != 0 {
                v1c = v1c.wrapping_add(500);
                v34 = v34.wrapping_sub(500);
            }
        }
        let fixture = Fixture(m.r#match());
        let (mut v44, mut v4c, mut v50) = (0i32, 0i32, 0i32);
        let comp = fixture.competition();
        let mut edi: i32 = if !comp.is_null() { (comp.reputation() as i32 - 12) * 25 } else { 0 };
        let mut v30 = edi.wrapping_mul(-4);
        let mut v38 = 0i32;
        let lp = side_of_player(p);
        let (marca_p, clube_p) = if lp != 0 {
            (fixture.away_side_mark(), fixture.away_club())
        } else {
            ((fixture.home_side_mark() as i8), fixture.home_club())
        };
        let table = read_usize(G_TACTICS);
        let sheet_p = p.staff();
        if sheet_p == Staff(exe::tactics_get_playmaker(table, clube_p, 0, (marca_p == 0) as u32)) {
            v1c = v1c.wrapping_add(1000);
        } else if sheet_p == Staff(exe::tactics_get_playmaker(table, clube_p, 1, (marca_p == 0) as u32)) {
            let pl0 = exe::tactics_get_playmaker(table, clube_p, 0, (marca_p == 0) as u32);
            let q = exe::match_man_find_match_player(m.addr() + engine::MATCH_MANAGERS + 208 * side_of_player(c) as usize, pl0);
            if q == 0 || read_i8(q + match_player::POSITION) < 0 {
                v1c = v1c.wrapping_add(1000);
            }
        } else {
            let a = p.vision() as f64;
            let r = ftol(a * a * read_f64(rdata::F64_NEG_5));
            edi = edi.wrapping_sub(r);
            v38 = r.wrapping_neg();
        }
        if ((exe::match_player_is_in_penalty_area(p, (lp == 0) as u8) as u32) as u8) != 0 {
            let b = ftol(p.technique() as f64 * p.pace() as f64 * read_f64(rdata::F64_NEG_5));
            let a = p.finishing() as f64;
            let d = ftol(a * a * read_f64(rdata::F64_5)).wrapping_sub(b);
            edi = edi.wrapping_add(d);
            v38 = v38.wrapping_add(d);
        }
        if t(0x70df40)(c.addr()) == 0 {
            let mc = exe::match_player_get_instructions(c);
            let level = if mc & 1 != 0 {
                let f = read_u32(m.addr() + formation_fields::SIZE * ls as usize + engine::TACTICS_FLAGS);
                if f & 8 != 0 { 3 } else if f & 4 != 0 { 2 } else if f & 2 != 0 { 1 } else { 0 }
            } else if exe::match_player_get_instructions(c) & 0x10 != 0 {
                3
            } else if exe::match_player_get_instructions(c) & 8 != 0 {
                2
            } else if exe::match_player_get_instructions(c) & 4 != 0 {
                1
            } else {
                0
            };
            match level {
                3 => {
                    edi = edi.wrapping_sub(1000);
                    v30 = v30.wrapping_add(1000);
                }
                2 => {
                    edi = edi.wrapping_sub(750);
                    v30 = v30.wrapping_add(500);
                }
                1 => {
                    edi = edi.wrapping_add(250);
                    v30 = v30.wrapping_sub(250);
                }
                _ => {}
            }
        }
        let mut v3c = edi;
        // target offset
        let (mut tx, mut ty, mut moveu) = (px, py, 0u8);
        if role != 1 {
            let prod = p.moment_anticipation() as i32 * p.moment_pace() as i32 * c.moment_vision() as i32 * 38;
            let lim = prod as f64 * read_f64(rdata::F64_0_1);
            let r = random(v34.wrapping_mul(6));
            let (mut x78, mut y77) = (0i8, 0i8);
            if !((r as f64) > lim) && exe::cm3_match_engine_choose_move_cell(m, p, &mut x78, &mut y77, 0) != 0 {
                x78 = x78.clamp(0, 8);
                y77 = y77.clamp(0, 11);
                if !(x78 == px && y77 == py) {
                    tx = x78;
                    ty = y77;
                    moveu = 1;
                    d58 = nearest_active_distance(m, adv, tx, ty);
                    if player_table(p.addr()) & 0x40 != 0 {
                        v1c = v1c.wrapping_add(p.moment_pace() as i32 * p.moment_anticipation() as i32 * 50);
                    }
                }
            }
        }
        // offside: cells beyond the line (0x8eaf/0x8eb0)
        let mut k7c: i8 = if lp == 1 { m.offside_line_side1().wrapping_sub(py) } else { py.wrapping_sub(m.offside_line() as i8) }.wrapping_add(1);
        if k7c > -2
            && *((m.addr() + formation_fields::SIZE * (lp == 0) as usize + engine::TACTICS_FLAGS) as *const u32) & tactics_flags::OFFSIDE_TRAP != 0
            && c.moment_decisions() != 0
        {
            let b = p.moment_movement() as i32;
            if b < random(0x32) {
                k7c = k7c.wrapping_add(1);
            }
        }
        if request == 0x36 {
            k7c = -4;
        } else if k7c >= 0 {
            k7c = k7c.wrapping_mul(k7c).wrapping_add(1);
            let q = k7c as i32;
            let b = p.moment_movement() as i32;
            if b < random((q * 5 + 5) * 2) {
                v1c = v1c.wrapping_sub((c.moment_vision() as i32 * 400 + 500).wrapping_mul(q).wrapping_mul(q));
            }
        }
        let target_area = in_the_box(tx, ty, ls); // [0x11]
        let target_area_def = in_the_box(tx, ty, if ls == 1 { 0 } else { 1 }); // [0x12]
        let (by_i, ty_i) = (by as i32, ty as i32);
        let d60 = by_i - ty_i;
        let d68 = grid_distance_or_1000(bx as i32 - tx as i32, d60);
        // closing in on the target
        let mut n = 0i8;
        for kk in 0..20 {
            let q = m.player(adv as i8, kk).addr();
            if read_i8(q + match_player::POSITION) < 0 || player_table(q) == 1 {
                continue;
            }
            let d = distance_to_point(q, tx, ty) as f64;
            if d == read_f64(rdata::F64_0) || d.is_nan() {
                n = n.wrapping_add(3);
            } else if !(d > read_f64(rdata::F64_1_5)) {
                n = n.wrapping_add(1);
            }
        }
        let n_i = n as i32;
        v1c = v1c.wrapping_add((5 - n_i) * 400);
        if target_area && n < 3 && k7c < 1 {
            v1c = v1c.wrapping_add(ftol(game_pow((3 - n_i) as f64, read_f64(rdata::F64_3)) * read_f64(rdata::F64_100)));
        }
        let mut s72 = 0u16;
        if c.preferred_foot() != exe::match_player_choose_kicking_foot(c, 0x5d, bx, by, tx, ty, d68, &mut s72) as i8 {
            v1c = v1c.wrapping_sub(random(c.weak_foot_deficit() as i32 * 400));
        }
        if request == 0x34 || request == 0x37 {
            let sum = |extra: f32| {
                p.flair() as f64 * read_f32(rdata::F32_100) as f64 + p.finishing() as f64 * read_f32(rdata::F32_50) as f64
                    + p.crossing() as f64 * read_f32(rdata::F32_50) as f64
                    + extra as f64
            };
            let val = if target_area {
                Some(read_f32(rdata::F32_4000) as f64 - exe::match_player_distance_to_opponent_goal(p) as f64 * read_f32(rdata::F32_1000) as f64 + p.jumping() as f64 * read_f32(rdata::F32_100) as f64)
            } else if (d68 as f64) < read_f64(rdata::F64_3) {
                if n == 0 {
                    Some(sum(read_f32(rdata::F32_3000)))
                } else if (n_i as f64) < read_f64(rdata::F64_3) {
                    Some(sum(read_f32(rdata::F32_2000)))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(v) = val {
                v1c = v1c.wrapping_add(ftol(v));
            }
        }
        if !(d58 as f64 <= read_f64(rdata::F64_1_5) || d58.is_nan()) && !target_area {
            let e = c.moment_decisions() as i32 + 5;
            v30 = v30.wrapping_add(ftol((-700 * e) as f64 / factor_nation as f64));
            v44 = ftol((-500 * e) as f64 / factor_nation as f64);
        } else if moveu == 0 {
            let x = (30 - c.moment_vision() as i32) as f64 * (read_f32(rdata::F32_10) as f64 - p.jumping() as f64) * factor_nation as f64;
            v30 = v30.wrapping_add(ftol(x * read_f32(rdata::F32_NEG_40) as f64));
            v44 = ftol(x * read_f32(rdata::F32_NEG_20) as f64);
        }
        if role == 1 {
            if t(0x70dfa0)(c.addr()) == 0 && random(100000) != 0 {
                continue;
            }
            let v = c.moment_decisions() as i32;
            if t(0x70def0)(c.addr()) == 0 {
                v1c = v1c.wrapping_add(ftol((-1000 * v) as f64 * (d58 as f64 + read_f64(rdata::F64_0_1))));
            }
            v44 = v44.wrapping_add(-1000 - 2200 * v);
            v30 = v30.wrapping_add(-2000 - 5000 * v);
            v38 = v38.wrapping_add(-1500 * v);
        }
        if role_of(c) == 1 {
            v1c = v1c.wrapping_sub(1000);
        }
        if area_defended {
            if (d58 as f64) < read_f64(rdata::F64_2) && player_table(c.addr()) == 1 && t(0x70dfa0)(p.addr()) != 0 {
                v1c = v1c.wrapping_sub(2000);
            }
            if target_area_def {
                v1c = v1c.wrapping_add(ftol(c.moment_decisions() as f64 * d58 as f64 * d58 as f64 * read_f32(rdata::F32_NEG_20000) as f64));
            }
        }
        if target_area_def {
            v1c = v1c.wrapping_sub(ftol((c.moment_decisions() as i32 * 32 + 200) as f64 * d58 as f64));
        }
        let alcanca_r = exe::can_run_into_central_box(c, tx, ty);
        if alcanca_r != 0 {
            let v = c.moment_decisions() as f64;
            let a = p.jumping() as f64 * read_f32(rdata::F32_100) as f64;
            let b = c.crossing() as f64 * read_f32(rdata::F32_100) as f64;
            v4c = ftol((a + read_f32(rdata::F32_500) as f64) * v * read_f32(rdata::F32_0_1000000015) as f64 + b);
            v50 = ftol((read_f32(rdata::F32_3000) as f64 - a) * v * read_f32(rdata::F32_0_1000000015) as f64 + b);
            if (exe::match_player_get_instructions(c) >> 32) & 4 != 0 {
                let w = ftol(c.teamwork() as f64 * read_f32(rdata::F32_100) as f64 + read_f32(rdata::F32_500) as f64);
                v4c = v4c.wrapping_add(w);
                v50 = v50.wrapping_add(w);
            }
            v30 = v30.wrapping_sub(2000);
            v38 = v38.wrapping_sub(2000);
            v3c = v3c.wrapping_sub(2000);
        }
        if exe::match_player_get_instructions(c) & 0x40 != 0 && ((ls == 0 && px <= 2) || (ls == 1 && px >= 6)) {
            v1c = v1c.wrapping_add(1000);
        }
        if exe::match_player_get_instructions(c) & 0x100 != 0 && ((ls == 0 && px >= 6) || (ls == 1 && px <= 2)) {
            v1c = v1c.wrapping_add(1000);
        }
        if exe::match_player_get_instructions(c) & 0x80 != 0 && t(0x70df20)(p.addr()) == 0 && alcanca_r == 0 {
            v1c = v1c.wrapping_add(1000);
        }
        // proximity to the area (the original’s branches at 0x6c7c95..0x6c7d5f)
        {
            let bottom = |y: i8| if ls == 1 { y < 3 } else if ls == 0 { y > 8 } else { false };
            let minus = |v1c: &mut i32, d58: &mut f32, q: i32| {
                *d58 = 0.0;
                *v1c = v1c.wrapping_sub(q);
            };
            if area_attacked && !target_area {
                minus(&mut v1c, &mut d58, 4000);
            } else if !area_attacked && target_area {
                d58 = (d58 as f64 * d58 as f64 + read_f64(rdata::F64_1)) as f32;
            } else {
                #[derive(Clone, Copy)]
                enum L {
                    Cf3,
                    Cce,
                    Cec,
                    Cfc,
                    D20,
                    D25,
                    D43,
                    D4a,
                    Fim,
                }
                let mut l = if bx <= 2 {
                    L::Cf3
                } else if area_attacked {
                    L::Cce
                } else if bottom(by) {
                    if bx < 6 { L::Cfc } else { L::Cce }
                } else {
                    L::Cf3
                };
                loop {
                    l = match l {
                        L::Cce => if bottom(ty) { L::Cec } else { L::Cf3 },
                        L::Cec => if tx < 2 { L::D4a } else { L::Cf3 },
                        L::Cf3 => {
                            if bx >= 6 {
                                L::Fim
                            } else if area_attacked {
                                L::D25
                            } else {
                                L::Cfc
                            }
                        }
                        L::Cfc => if bottom(by) { L::D20 } else { L::Fim },
                        L::D20 => if bx > 2 { L::Fim } else { L::D25 },
                        L::D25 => if bottom(ty) { L::D43 } else { L::Fim },
                        L::D43 => if tx <= 6 { L::Fim } else { L::D4a },
                        L::D4a => {
                            minus(&mut v1c, &mut d58, 2000);
                            L::Fim
                        }
                        L::Fim => break,
                    };
                }
            }
        }
        if ((ls == 0 && by >= ty) || (ls == 1 && by <= ty)) && t(0x70dfa0)(p.addr()) != 0 {
            v30 = v30.wrapping_sub(5000);
            v38 = v38.wrapping_sub(3000);
            v44 = v44.wrapping_sub(3000);
        }
        let zera = |v1c: &mut i32, d58: &mut f32, v: f64, k: f32| {
            *d58 = v as f32;
            if v < read_f64(rdata::F64_0) || v.is_nan() {
                *v1c = v1c.wrapping_add(ftol(*d58 as f64 * *d58 as f64 * k as f64));
                *d58 = 0.0;
            }
        };
        if ls == 0 && by > ty {
            let v = d58 as f64 - (d60 as f64 - read_f64(rdata::F64_0_5));
            zera(&mut v1c, &mut d58, v, read_f32(rdata::F32_NEG_500));
        } else if ls == 1 && by < ty {
            let v = d58 as f64 - ((ty_i - by_i) as f64 - read_f64(rdata::F64_0_5));
            zera(&mut v1c, &mut d58, v, read_f32(rdata::F32_NEG_500));
        } else {
            let mut cnt = 0i8;
            for kk in 0..20 {
                let q = m.player(ls, kk).addr();
                if read_i8(q + match_player::POSITION) >= 0 && ((ls == 1 && read_i8(q + match_player::CELL_Y) < ty) || (ls == 0 && read_i8(q + match_player::CELL_Y) > ty)) {
                    cnt = cnt.wrapping_add(1);
                }
            }
            if cnt == 0 {
                d58 = (d58 as f64 + d58 as f64 + read_f64(rdata::F64_1)) as f32;
            } else if !(2..=6).contains(&tx) && t(0x70dfa0)(p.addr()) == 0 && (exe::match_player_get_instructions(p) >> 32) & 4 != 0 {
                d58 = (d58 as f64 * read_f64(rdata::F64_1_5) + read_f64(rdata::F64_1)) as f32;
            }
        }
        if k7c >= 0 {
            let v = d58 as f64 - k7c as f64;
            zera(&mut v1c, &mut d58, v, read_f32(rdata::F32_NEG_200));
        }
        v1c = v1c.wrapping_add(ftol(d58 as f64 * d58 as f64 * read_f32(rdata::F32_100) as f64));
        let near = (ls == 0 && by >= ty) || (ls == 1 && by <= ty);
        let mut c2 = true;
        if near && (d58 as f64) < read_f64(rdata::F64_3_1) && !(if ls == 1 { ty < 3 } else if ls == 0 { ty > 8 } else { false })
            && !(c.moment_decisions() == 0 && c.moment_vision() == 0)
        {
            c2 = false;
            let s: i16 = if t(0x70def0)(p.addr()) != 0 {
                ftol(read_f32(rdata::F32_1500) as f64 - d58 as f64 * read_f32(rdata::F32_375) as f64) as i16
            } else {
                ftol(read_f32(rdata::F32_1000) as f64 - d58 as f64 * read_f32(rdata::F32_250) as f64) as i16
            };
            if ls == 0 {
                v1c = v1c.wrapping_sub((d60 + 1).wrapping_mul(s as i32));
            } else if ls == 1 {
                v1c = v1c.wrapping_sub((ty_i - by_i + 1).wrapping_mul(s as i32));
            }
        }
        if c2 {
            if d58 < read_f32(rdata::F32_2) && t(0x70dfa0)(p.addr()) != 0 {
                v1c = v1c.wrapping_sub(1500);
            } else if role != 1 {
                let v10 = c.moment_vision() as i32 + 10;
                v1c = v1c.wrapping_add(ftol(v10 as f64 * d58 as f64 * d58 as f64));
                let bottom_t = if ls == 1 { ty < 3 } else if ls == 0 { ty > 8 } else { false };
                if bottom_t {
                    if exe::cm3_match_engine_has_free_cell_ahead(m, p) != 0 {
                        v1c = v1c.wrapping_add(v10 * 20);
                    } else if exe::cm3_match_engine_is_path_ahead_clear(m, p, 0) != 0 {
                        v1c = v1c.wrapping_add(v10 * 50);
                    }
                } else if t(0x70dfa0)(p.addr()) == 0 {
                    if exe::cm3_match_engine_has_free_cell_ahead(m, p) != 0 {
                        v1c = v1c.wrapping_add(80 + c.moment_vision() as i32 * 8);
                    } else if exe::cm3_match_engine_is_path_ahead_clear(m, p, 0) != 0 {
                        v1c = v1c.wrapping_add(v10 * 20);
                    }
                }
                if (ls == 0 && ty > by) || (ls == 1 && ty < by) {
                    v1c = v1c.wrapping_add(ftol(v10 as f64 * d58 as f64 * d58 as f64));
                }
            }
        }
        let g = p.busy() as i32;
        if g > 1 {
            v1c = v1c.wrapping_add(-50 * (c.moment_vision() as i32 + 4) * g * g);
        }
        let s74r = random(s74 as i8 as i32) as i8;
        let q = s74r as i32 * s74r as i32;
        v44 = v44.wrapping_sub(155 * q);
        let v3c2 = v3c.wrapping_sub(500 * q);
        v38 = v38.wrapping_sub(155 * q);
        let v30b = v30.wrapping_sub(25 * q);
        let mut base = v1c;
        if random(c.staff().professionalism() as i32 + 1) == 0 {
            let (fp, fc) = (p.staff(), c.staff());
            if exe::staff_is_disliked_by(fp, fc) != 0 {
                continue;
            }
            if exe::staff_is_favoured_by(fp, fc) != 0 {
                base = base.wrapping_add(1000);
            }
        }
        // move type and final rating
        let mut kind: i8 = -1;
        let mut rating: i32 = -100000;
        let lim = read_f32(rdata::F32_5) as f64 - (read_f32(rdata::F32_21) as f64 - c.strength() as f64) * read_f64(rdata::F64_0_1666666667);
        let d = d68 as f64;
        let entre = |hi: f64, lo: f64| !(d > hi || d.is_nan()) && !(d < lo);
        if request < 0 {
            let pa = m.ball_height();
            if pa == 4 {
                if d > read_f32(rdata::F32_2) as f64 {
                    continue;
                }
                kind = 0x3d;
                rating = base;
            } else {
                if !(lim < d) && !(d < read_f32(rdata::F32_4) as f64) {
                    rating = v30b;
                    kind = 0x1e;
                }
                if alcanca_r != 0 {
                    if entre(read_f32(rdata::F32_5) as f64, read_f32(rdata::F32_1) as f64) && v4c > rating {
                        rating = v4c;
                        kind = 8;
                    }
                    if entre(read_f32(rdata::F32_5) as f64, read_f32(rdata::F32_1) as f64) && v50 > rating {
                        rating = v50;
                        kind = 7;
                    }
                }
                if !(d > read_f32(rdata::F32_2) as f64 || d.is_nan()) && v3c2 > rating && pa < 3 {
                    rating = v3c2;
                    kind = 0xb;
                }
                if entre(read_f32(rdata::F32_4) as f64, read_f32(rdata::F32_3) as f64) && v38 > rating {
                    rating = v38;
                    kind = 0x3c;
                }
                if entre(read_f32(rdata::F32_3) as f64, read_f64(rdata::F64_1_5)) && v44 > rating {
                    rating = v44;
                    kind = 0x1f;
                }
                rating = rating.wrapping_add(base);
            }
        } else {
            kind = request;
            let away = -100000i32;
            rating = match request {
                6 | 8 => if entre(read_f32(rdata::F32_5) as f64, read_f32(rdata::F32_1) as f64) { v4c.wrapping_add(base) } else { away },
                7 => if entre(read_f32(rdata::F32_5) as f64, read_f32(rdata::F32_1) as f64) { v50.wrapping_add(base) } else { away },
                0xb => if d > read_f32(rdata::F32_2) as f64 || d.is_nan() { away } else { base.wrapping_add(v3c2) },
                0x1e | 0x5a => if lim < d || d < read_f32(rdata::F32_4) as f64 { away } else { v30b.wrapping_add(base) },
                0x1f => if entre(read_f32(rdata::F32_3) as f64, read_f64(rdata::F64_1_5)) { v44.wrapping_add(base) } else { away },
                0x34 => {
                    if entre(read_f64(rdata::F64_5_5), read_f64(rdata::F64_3)) && tx > 1 && tx < 7 && !(3..=8).contains(&ty) {
                        v38.wrapping_add(base)
                    } else {
                        base.wrapping_add(v3c2)
                    }
                }
                0x36 => {
                    if (c.throw_ins() as f64 * read_f64(rdata::F64_0_1) + read_f32(rdata::F32_1) as f64) < d {
                        away
                    } else {
                        base
                    }
                }
                0x37 => if lim < d || d < read_f32(rdata::F32_4) as f64 { base.wrapping_add(v3c2) } else { v30b.wrapping_add(base) },
                0x3c => if entre(read_f32(rdata::F32_4) as f64, read_f32(rdata::F32_3) as f64) { v38.wrapping_add(base) } else { away },
                0x3d => if d > read_f32(rdata::F32_2) as f64 || d.is_nan() { away } else { base },
                _ => base,
            };
        }
        if kind >= 0 && rating > *best {
            *best = rating;
            *kind_out = kind;
            res = p.addr();
            *moveu_out = moveu;
            *x_out = tx;
            *y_out = ty;
        }
    }
    res
}

/// the list of active players (`position()` ≥ 0) at `engine::ACTIVE_LIST`, count at `engine::ACTIVE_LIST_COUNT`. For
/// each slot 0..20 draws (`exe::utils_random`(2)) which side goes first. Sorts with the CRT `qsort` (`exe::crt_qsort`)
/// and the game's own compare (`action_order`, which reads the engine at `G_ACTION_ORDER_MATCH_ENGINE`)
/// Original: `player_order` (0x6bd760, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn player_order(m: usize) {
    let m = Engine(m);
    let n = (m.addr() + engine::ACTIVE_LIST_COUNT) as *mut i8;
    *n = 0;
    let list = (m.addr() + engine::ACTIVE_LIST) as *mut usize;
    for i in 0..20usize {
        let first = random(2) as i8;
        for side in [(first as isize) as usize, (first == 0) as usize] {
            let p = m.player(side as i8, i);
            if p.position() >= 0 {
                *list.offset(*n as isize) = p.addr();
                *n = (*n).wrapping_add(1);
            }
        }
    }
    write_usize(G_ACTION_ORDER_MATCH_ENGINE, m.addr());
    if crate::rng::in_stream() {
        // performance (branch desempenho): a match on another thread sorts with its own engine (the global is shared)
        ACTION_ORDER_ENGINE.with(|e| e.set(m.addr()));
        crate::vc6crt::qsort(m.addr() + engine::ACTIVE_LIST, *n as i32 as u32 as usize, 4, action_order as usize);
        ACTION_ORDER_ENGINE.with(|e| e.set(0));
        return;
    }
    exe::crt_qsort(m.addr() + engine::ACTIVE_LIST, (*n as i32) as u32, (4) as u32, 0x6bd840);
}

thread_local! {
    /// The engine `action_order` sorts for, on a thread playing a match of its own (0: the global).
    static ACTION_ORDER_ENGINE: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// the order of the 11 takers of each side at `engine::PENALTY_TAKER_ORDER` + 11 × side (−1 first), marking those
/// chosen in each side's 20 slots at `engine::SHOOTOUT_TAKEN` (zeroed first). Side's manager (`engine::SIDE0_MANAGER` +
/// 208 × side) human, with `classification()`, without `exe::human_manager_is_on_holiday` and (with
/// `engine::SIDE0_MANAGER_TACTIC_SLOT`) national team or with `exe::human_manager_controls_reserve_team`: the order
/// comes from the tactics table (`exe::tactics_get_shootout_taker_slot` on `G_TACTICS`). Otherwise, `choose_taker` type
/// 5; with no one, clears the side's marks and repeats the turn
/// Original: `penalty_order` (0x6be520, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn penalty_order(m: usize) {
    let m = Engine(m);
    core::ptr::write_bytes((m.addr() + engine::SHOOTOUT_TAKEN) as *mut u8, 0, 40);
    core::ptr::write_bytes((m.addr() + engine::PENALTY_TAKER_ORDER) as *mut u8, 0xff, 22);
    let h = *(G_HUMAN_MANAGER as *const usize);
    for side in 0..2i8 {
        let l = side as usize;
        let mut team = 0i8;
        while team < 11 {
            let manager = Staff(*((m.addr() + engine::SIDE0_MANAGER + 208 * l) as *const usize));
            let persons = *(G_STAFF_COUNT as *const i32);
            let by_table = !manager.is_null()
                && (persons.wrapping_sub(16)..persons).contains(&*(manager.addr() as *const i32))
                && (manager.classification() as i8) != 0
                && exe::human_manager_is_on_holiday(h, manager) == 0
                && (read_i8(m.addr() + 208 * l + engine::SIDE0_MANAGER_TACTIC_SLOT) == 0 || {
                    let fixture = m.r#match();
                    exe::database_is_national_team(*((fixture + if side == 0 { 0x1c } else { 0x20 }) as *const usize)) != 0
                        || exe::human_manager_controls_reserve_team(h, *((m.addr() + engine::SIDE0_MANAGER + 208 * l) as *const usize)) != 0
                });
            let chosen = if by_table {
                let fixture = m.r#match();
                let (marca, club) = if side == 0 {
                    (read_i8(fixture + fixture::HOME_SIDE_MARK), *((fixture + fixture::HOME_CLUB) as *const usize))
                } else {
                    (read_i8(fixture + fixture::AWAY_SIDE_MARK), *((fixture + fixture::AWAY_CLUB) as *const usize))
                };
                Some(exe::tactics_get_shootout_taker_slot(*(G_TACTICS as *const usize), club, team, (marca == 0) as u32) as i8)
            } else {
                let c = exe::cm3_match_engine_pick_restart_taker(m, side, 5, m.addr() + engine::SHOOTOUT_TAKEN);
                if c == 0 {
                    team = team.wrapping_sub(1);
                    core::ptr::write_bytes((m.addr() + engine::SHOOTOUT_TAKEN + 20 * l) as *mut u8, 0, 20);
                    None
                } else {
                    Some(*(c as *const i8))
                }
            };
            if let Some(e) = chosen {
                *((m.addr() as isize + (engine::PENALTY_TAKER_ORDER as isize) + 11 * l as isize + team as isize) as *mut i8) = e;
                *((m.addr() as isize + (engine::SHOOTOUT_TAKEN as isize) + 20 * l as isize + e as isize) as *mut u8) = 1;
            }
            team = team.wrapping_add(1);
        }
    }
}

/// Is side `lado` currently controlled by its decision-maker? Never in match types 1 or 9; for a human-managed club, by
/// flag 0x4000 of the side's tactics block (0x9766 + 6371 x side); otherwise when the side's mode (+0x1ab) is 3 or 4.
/// Returns 1 or 0.
pub(crate) unsafe extern "thiscall" fn side_under_control(m: usize, side: i8) -> u8 {
    let m = Engine(m);
    let fixture = Fixture(m.r#match());
    let kind = fixture.category() as i8;
    if kind == 1 || kind == 9 {
        return 0;
    }
    let club = *((fixture.addr() + if side != 0 { 0x20 } else { 0x1c }) as *const usize);
    let l = side as isize;
    if exe::human_manager_is_human_club(club, 0, ((fixture.home_side_mark() as i8) as u8) as u32, (0) as u32, 0) != 0 {
        (*((m.addr() as isize + (formation_fields::SIZE as isize) * l + (engine::TACTICS_FLAGS as isize)) as *const u32) & 0x4000 != 0) as u8
    } else {
        let mode = *((m.addr() as isize + l + (engine::SIDE_STANCE as isize)) as *const i8);
        (mode == 3 || mode == 4) as u8
    }
}

/// Distance (plus the 0x968990 offset) from (x, y) to the goal that player j's side attacks, from the 0xa15e44 table.
pub(crate) unsafe fn match_eng_distance_to_goal(j: MatchPlayer, x: i32, y: i32) -> f32 {
    let dl = if side_of_player(j) == 0 { y } else { y - 11 };
    let (c, l) = ((x - 4).wrapping_abs() as i8, dl.wrapping_abs() as i8);
    let d = if (0..=8).contains(&c) && (0..=11).contains(&l) {
        *((0xa15e44 + 4 * (l as isize * 9 + c as isize)) as *const f32)
    } else {
        read_f32(rdata::F32_1000)
    };
    (d as f64 + read_f32(rdata::F32_5) as f64) as f32
}

/// How many opponents of side s surround (x, y): 3 for each at distance zero, 1 for each within 0x968940; inactive and
/// goalkeepers excluded.
pub(crate) unsafe fn surround_count(m: Engine, s: usize, x: i8, y: i8) -> i8 {
    let mut n = 0i8;
    for i in 0..20 {
        let p = m.player(s as i8, i);
        if p.position() < 0 || player_table(p.addr()) == 1 {
            continue;
        }
        let d = distance_to_point(p.addr(), x, y) as f64;
        if d == read_f64(rdata::F64_0) || d.is_nan() {
            n = n.wrapping_add(3);
        } else if !(d > read_f64(rdata::F64_1_5)) {
            n = n.wrapping_add(1);
        }
    }
    n
}

pub(crate) static mut TABELA65: Vec<u8> = Vec::new();
pub(crate) static mut CLUBES74: Vec<u8> = Vec::new();

/// Fatigue bonus of the draw: ftol(0x96d2d8 - goal distance x 0x968a78).
pub(crate) unsafe fn goal_distance_bonus(d: f32) -> i32 {
    ftol(read_f32(rdata::F32_225) as f64 - d as f64 * read_f32(rdata::F32_10) as f64)
}

/// Reputation used in the target rating: home if same nation as the player, current if both clubs share a nation, else
/// world; in hundreds minus 50.
pub(crate) unsafe fn target_reputation(j: MatchPlayer, p: MatchPlayer, clubs: (Club, Club)) -> i32 {
    let sheet = p.player();
    let nation = |q: MatchPlayer| read_u32(q.staff().addr() + staff::NATION);
    let off = if nation(j) == nation(p) {
        9
    } else if clubs.0 != Club(0) && clubs.1 != Club(0) && *(((clubs.0).addr() + club::NATION) as *const u32) == read_u32((clubs.1).addr() + club::NATION) {
        0xb
    } else {
        0xd
    };
    (read_i16(sheet.addr() + off) as i32) / 100 - 50
}

/// Chooses the opponent that player `j` will mark, or 0: none if his position has instruction bit 1; the designated
/// man-marking target if active; otherwise scores the ball holder (if near) and the opponents in the 3 x 3 cells around
/// his formation cell (rolls, surrounding players, distance to goal, attributes, role, reputation) and returns the
/// best; the one stored in +0x1aa may be picked at once.
pub(crate) unsafe extern "thiscall" fn who_to_mark(m: usize, j: usize) -> usize {
    let m = Engine(m);
    let j = MatchPlayer(j);
    let side_j = side_of_player(j) as usize;
    if position_byte(m.addr() + engine::TACTICS + formation_fields::SIZE * side_j, j.position() as i8) & 1 != 0 {
        return 0;
    }
    let d = MatchPlayer(designated_marked(j.addr()));
    if !d.is_null() && d.position() >= 0 {
        return d.addr();
    }
    let s = (side_j == 0) as usize; // the opposing side
    let fixture = Fixture(m.r#match());
    let (c1c, c20) = (fixture.home_club(), fixture.away_club());
    let clubs = if s == 1 { (c1c, c20) } else { (c20, c1c) };
    let (mut x, mut y) = (0i8, 0i8);
    position_place_players(m.addr(), j.addr(), &mut x, &mut y, 1);
    let bonus = j.moment_positioning();
    let away_of_half = |q: usize| -> bool {
        bonus != 0 && player_condition(q) != 0 && if s == 0 { y >= 6 } else { y < 6 }
    };
    let mut best = 0usize;
    let mut rating_best = 0i16;
    let mut store = |q: usize, rating: i32| {
        if best == 0 || rating as i16 > rating_best {
            best = q;
            rating_best = rating as i16;
        }
    };

    // who has the ball (the ”row” y-2 of the original’s loop)
    let c = m.ball_holder();
    let y0 = y.wrapping_sub(2);
    if y0 <= y.wrapping_add(1) && x.wrapping_sub(1) <= x.wrapping_add(1) && !c.is_null() {
        let (cx, cy) = (c.cell_x(), c.cell_y());
        // the original measures from the player with the ball to `j`’s position
        if !(distance_to_point(c.addr(), j.cell_x(), j.cell_y()) as f64 > read_f64(rdata::F64_2)) {
            let f1c = grid_distance_or_1000(cx as i32 - x as i32, cy as i32 - y as i32);
            let n17 = surround_count(m, s, cx, cy);
            let f18 = match_eng_distance_to_goal(j, cx as i32, cy as i32);
            let v16 = c.marker_count();
            if v16 != 3 && !away_of_half(c.addr()) {
                let mut a = random(5 * (21 - bonus as i32));
                // the original’s `fld [esp+0x1c]` runs with the roll argument still on the stack: and f18
                if (f18 as f64) < read_f64(rdata::F64_5) && c.moment_flair() != 0 {
                    a = a.wrapping_add(goal_distance_bonus(f18));
                }
                if (random(30) as f64) < c.long_shots() as f64 && (random(30) as f64) < j.long_shots() as f64 {
                    a = a.wrapping_add(goal_distance_bonus(f18));
                }
                let mut b = a.wrapping_sub(100 * v16 as i32);
                if closest_to_goal(m.addr(), c.addr()) != 0 {
                    if c == j.marking_target() {
                        return c.addr();
                    }
                    b = b.wrapping_add(0xaf);
                } else if c == j.marking_target() && random(v16 as i32 + 1) == 0 {
                    return c.addr();
                }
                let mut e = (c.shots_on_target() as i32 + c.shots() as i32 + 0x14) * 10;
                e = e.wrapping_sub(ftol(f18 as f64 * f18 as f64 - read_f32(rdata::F32_100) as f64));
                let n = n17 as i32;
                e = e.wrapping_sub(n.wrapping_mul(n).wrapping_mul(n));
                e = e.wrapping_add(c.match_rating() as i32 / 200);
                e = e.wrapping_sub(ftol(c.assists() as f64 * read_f64(rdata::F64_NEG_7_5)));
                e = e.wrapping_sub(ftol(f1c as f64 * f1c as f64 * read_f32(rdata::F32_50) as f64));
                b = b.wrapping_add(e);
                store(c.addr(), b.wrapping_add(target_reputation(j, c, clubs)));
            }
        }
    }

    // the surrounding cells
    let mut r = y.wrapping_sub(1);
    while r <= y.wrapping_add(1) {
        if !(0..=11).contains(&r) {
            r = r.wrapping_add(1);
            continue;
        }
        let mut col = x.wrapping_sub(1);
        while col <= x.wrapping_add(1) {
            if !(0..=8).contains(&col) {
                col = col.wrapping_add(1);
                continue;
            }
            let cell = m.cell(col, r);
            if *cell.count(s as i8) == 0 {
                col = col.wrapping_add(1);
                continue;
            }
            let f1c = grid_distance_or_1000(col as i32 - x as i32, r as i32 - y as i32);
            let n14 = surround_count(m, s, col, r);
            let f18 = match_eng_distance_to_goal(j, col as i32, r as i32);
            let mut k = 0i8;
            while k < *cell.count(s as i8) {
                let q = cell.occupant(s as i8, k);
                k = k.wrapping_add(1);
                let Some(q) = q.map(|q| q.addr()) else { continue };
                let ponta = m.ball_holder();
                if q == ponta.addr() {
                    continue;
                }
                let v16 = read_i8(q + match_player::MARKER_COUNT);
                if v16 == 3 || away_of_half(q) {
                    continue;
                }
                if q != ponta.addr() && q != m.set_piece_taker() {
                    let marks = read_u32(m.addr() + engine::TACTICS_FLAGS + formation_fields::SIZE * side_j);
                    let dif = difference_of_player(q) as i8;
                    if if marks & 0x400 != 0 && bonus != 0 { dif >= 0 } else { dif > 0 } {
                        continue;
                    }
                }
                let mut a = random(5 * (21 - bonus as i32));
                if (random(30) as f64) < read_f32(q + match_player::JUMPING) as f64 && (random(30) as f64) < j.jumping() as f64 {
                    a = a.wrapping_add(goal_distance_bonus(f18));
                }
                a = a.wrapping_sub(100 * v16 as i32);
                let stored = j.marking_target();
                if closest_to_goal(m.addr(), q) != 0 {
                    if q == stored.addr() {
                        return q;
                    }
                    a = a.wrapping_add(0xaf);
                } else if q == stored.addr() && random(v16 as i32 + 1) == 0 {
                    if is_the_stored(q) != 0 || q == m.set_piece_taker() {
                        return q;
                    }
                    a = a.wrapping_add(0x14);
                }
                let mut e = (read_u8(q + match_player::SHOTS_ON_TARGET) as i32 + read_u8(q + match_player::SHOTS) as i32 + 0xa) * 10;
                e = e.wrapping_sub(ftol(read_f64(rdata::F64_180) - read_i16(q + match_player::MATCH_RATING) as f64 * read_f64(rdata::F64_0_03)));
                e = e.wrapping_sub(ftol(f18 as f64 * f18 as f64 - read_f32(rdata::F32_100) as f64));
                e = e.wrapping_sub(ftol(read_u8(q + match_player::ASSISTS) as f64 * read_f64(rdata::F64_NEG_7_5)));
                let n = n14 as i32;
                e = e.wrapping_sub(n.wrapping_mul(n));
                e = e.wrapping_sub(ftol(f1c as f64 * f1c as f64 * read_f32(rdata::F32_50) as f64));
                let mut rating = a.wrapping_add(e);
                let pos = read_i8(q + match_player::POSITION);
                let role = |base: usize| -> u16 {
                    if (0..=10).contains(&pos) {
                        let t = read_usize(m.addr() + base + 4 * side_of_player(MatchPlayer(q)) as usize);
                        read_u16(t + 2 * pos as usize)
                    } else {
                        0
                    }
                };
                let w = role(engine::POSITION_TABLE);
                if w & 0x20 != 0 && w & 0x800 == 0 && w & 0x80 == 0 {
                    let sheet = PlayerSheet(read_usize(q + match_player::PLAYER));
                    rating = rating.wrapping_add(10 * sheet.free_role() as i32);
                } else {
                    let fixed = |v: u16| v == 0x140 || v == 0x240 || v == 0x440;
                    if (0..=10).contains(&pos) && !fixed(role(engine::POSITION_TABLE)) && fixed(role(engine::ARROW_TABLE)) {
                        rating = rating.wrapping_add(0x7d);
                    } else if mark_800000(q) != 0 {
                        rating = rating.wrapping_add(0x28);
                    }
                }
                store(q, rating.wrapping_add(target_reputation(j, MatchPlayer(q), clubs)));
            }
            col = col.wrapping_add(1);
        }
        r = r.wrapping_add(1);
    }
    best
}

/// Calls MATCH_PLAYER move_to_grid_cell for player j and cell (x, y).
pub(crate) unsafe fn move_to_cell(j: MatchPlayer, x: i8, y: i8) {
    exe::match_player_move_to_grid_cell(j, x, y);
}
/// Calls MATCH_PLAYER set_action_delay(0) for player j (field +0x2b).
pub(crate) unsafe fn clear_action_delay(j: MatchPlayer) {
    exe::match_player_set_action_delay(j, 0);
}
/// Calls MATCH_PLAYER take_possession for player j.
pub(crate) unsafe fn take_possession(j: MatchPlayer) {
    exe::match_player_take_possession(j);
}
/// Calls CM3_MATCH_ENGINE cobrador for a side and set-piece type.
pub(crate) unsafe fn pick_restart_taker(this: Engine, side: i8, kind: i8) -> MatchPlayer {
    MatchPlayer(exe::cm3_match_engine_pick_restart_taker(this, side, kind, 0))
}

/// throw-in for side `possession_side()`. Counts (`engine::THROW_INS` + 54 × side), puts the ball (`engine::BALL_X`,
/// `engine::BALL_Y`) inside the pitch, picks the taker (type 2), arranges the 40 players by the formation table
/// (`engine::FORMATION_TABLE`/`engine::FORMATION_TABLE` + 4 by the player's side; index: of the side taking?, position,
/// ball column and row; byte = column + 16 × row) and puts the taker on the ball, facing inwards (90 or 270). With no
/// taker the original shows an error box (no box here) and marks the engine (+0 = 1)
/// Original: `throw_in` (0x6c4290, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn throw_in(this: usize) {
    let this = Engine(this);
    let t = this.possession_side();
    let count = (this.addr() as isize + 54 * t as isize + (engine::THROW_INS as isize)) as *mut u8;
    *count = (*count).wrapping_add(1);
    let a7 = (this.addr() + engine::BALL_X) as *mut i8;
    let a8 = (this.addr() + engine::BALL_Y) as *mut i8;
    *a7 = (*a7).max(0).min(8);
    *a8 = (*a8).max(0).min(11);
    let c = MatchPlayer((pick_restart_taker(this, t, 2)).addr());
    for l in 0..2i8 {
        let own = (t as i32 == l as i32) as isize;
        for k in 0..20 {
            let j = this.player(l, k);
            let pos = j.position();
            if pos < 0 {
                continue;
            }
            let table = *((this.addr() + engine::FORMATION_TABLE + 4 * (j.side() == 1) as usize) as *const usize);
            let home = *((table as isize + 12 * ((own + 2 * pos as isize) * 9 + *a7 as isize) + *a8 as isize) as *const u8);
            move_to_cell(j, (home & 0xf) as i8, (home >> 4) as i8);
            clear_action_delay(j);
        }
    }
    if c.is_null() {
        *(G_MOUSE_LEFT_BUTTON_DOWN as *mut u32) = 0;
        *(this.addr() as *mut u8) = 1;
        return;
    }
    move_to_cell(c, *a7, *a8);
    take_possession(c);
    c.set_ball_control(200);
    c.set_facing(if *a7 != 0 { 270 } else { 90 });
}

/// counts (`engine::CORNER_KICKS` + 54 × side), marks the play (`set_piece_kind` = 3, `possession_side` = −1) and
/// arranges the 40: by the attacking role (`attacking_role`, side taking) or defending role (`defending_role`), some go
/// to drawn squares in the box (column 4 ± 1; row 5/6, or drawn 0..1/10..11), the others by the formation table (+0x3b
/// or +0x30). Taker (type 3) at the flag (column 0 or 8 by a draw against `ball_x()`; row 0 or 11)
/// Original: `corner` (0x6c4470, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn corner(this: usize) {
    let this = Engine(this);
    let t = this.possession_side();
    let count = (this.addr() as isize + 54 * t as isize + (engine::CORNER_KICKS as isize)) as *mut u8;
    *count = (*count).wrapping_add(1);
    this.set_set_piece_kind((3) as i8);
    this.set_possession_side(-1);
    for l in 0..2i8 {
        let own = t as i32 == l as i32;
        for k in 0..20 {
            let j = this.player(l, k);
            let pos = j.position();
            if pos < 0 {
                continue;
            }
            // area squares: ’a’ row drawn 0..1, ’b’ 10..11, ’c’ 6, ’d’ 5
            let r = if own { exe::match_player_get_attacking_set_piece_role(j) } else { exe::match_player_get_defending_set_piece_role(j) };
            let area = match (own, l == 1, r) {
                (true, true, 1) | (false, false, 4) => Some('a'),
                (true, false, 1) | (false, true, 4) => Some('b'),
                (true, true, 2) | (false, true, 3) => Some('c'),
                (true, false, 2) | (false, false, 3) => Some('d'),
                _ => None,
            };
            let (x, y) = match area {
                Some(z) => {
                    let mut x = 4i8.wrapping_sub(exe::utils_random(2) as i8);
                    x = x.wrapping_add(exe::utils_random(2) as i8);
                    let y = match z {
                        'a' => exe::utils_random(2) as i8,
                        'b' => 11i8.wrapping_sub(exe::utils_random(2) as i8),
                        'c' => 6,
                        _ => 5,
                    };
                    (x, y)
                }
                None => {
                    let table = *((this.addr() + if l == 0 { 0xf56e } else { 0xf572 }) as *const usize);
                    let desl = if own == (l == 0) { 0x3b } else { 0x30 };
                    let home = *((table as isize + 4 * 27 * (own as isize + 2 * pos as isize) + desl) as *const u8);
                    ((home & 0xf) as i8, (home >> 4) as i8)
                }
            };
            // off the pitch the original closes the game; `move_to` takes the nearest square (`on_the_pitch`)
            move_to_cell(j, x, y);
            clear_action_delay(j);
        }
    }
    let c = MatchPlayer((pick_restart_taker(this, t, 3)).addr());
    if c.is_null() {
        return leave_to_quick_simulation(this, t);
    }
    let r = exe::utils_random(2);
    let x = if this.ball_x() as i32 > 4 - r { 0 } else { 8 };
    move_to_cell(c, x, if t != 0 { 0 } else { 11 });
    take_possession(c);
    c.set_ball_control(200);
    if t == 0 {
        c.set_facing(if this.ball_x() != 0 { 90 } else { 270 });
    }
}

/// taker (type 5) with the ball on the spot (column 4; row 1 or 10, also in `ball_x`/`ball_y`); the stored goalkeepers
/// go to goal, those on rows 0..1 go to row 2 and those on 10..11 to row 9
/// Original: `penalty` (0x6c50d0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn penalty(this: usize) {
    let this = Engine(this);
    let t = this.possession_side();
    let c = pick_restart_taker(this, t, 5);
    if c.is_null() {
        return leave_to_quick_simulation(this, t);
    }
    take_possession(c);
    let row: i8 = if t != 0 { 1 } else { 10 };
    this.set_ball_x(4);
    this.set_ball_y(row);
    move_to_cell(c, 4, row);
    for k in 0..20 {
        for l in 0..2i8 {
            let j = this.player(l, k);
            if j.position() >= 0 && j != c {
                let goalkeeper = read_usize(this.addr() + if l == 0 { 0xf59e } else { 0xf5a2 });
                let y = j.cell_y();
                if j.addr() == goalkeeper {
                    move_to_cell(j, 4, if l == 0 { 0 } else { 11 });
                } else if y < 2 {
                    move_to_cell(j, j.cell_x(), 2);
                } else if y > 9 {
                    move_to_cell(j, j.cell_x(), 9);
                }
            }
            clear_action_delay(j);
        }
    }
}

/// The original's fatal error exit without the message: clears the mouse flag, runs the fatal cleanup and exits with
/// -1.
pub(crate) unsafe fn fatal_exit() -> ! {
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    let exit: unsafe extern "C" fn(i32) -> ! = core::mem::transmute(FN_CRT_EXIT);
    exe::game_fatal_cleanup();
    exe::shared_noop_ret0_5a8f60();
    exit(-1)
}

/// Nobody of side `side` is on the pitch: byte +0 of the engine hands the rest of the match to the quick simulation, as
/// the original's kick-off (0x6c51e0) and throw-in (0x6c4290) do.
/// fix (DEFEITOS_DO_ORIGINAL 0x6ceb90, 0x6cdd50): the original closes the game in the other set pieces and when the last
/// player goes off, and otherwise reads the fields of nobody (the goalkeeper of an empty side).
pub(crate) unsafe fn leave_to_quick_simulation(m: Engine, side: i8) {
    fixed!("0x6ceb90", "side {} has nobody on the pitch: the quick simulation decides the rest of the match (the original would close the game)", side);
    write_u8(m.addr(), 1);
}

/// Whether the quick simulation decides the rest of the match: it was said so, or nobody of a side is on the pitch any more.
pub(crate) unsafe fn left_to_quick_simulation(m: Engine) -> bool {
    for side in 0..2 {
        if read_i8(m.addr()) == 0 && (0..20).all(|k| m.player(side, k).position() < 0) {
            leave_to_quick_simulation(m, side);
        }
    }
    read_i8(m.addr()) != 0
}

/// `0x6ceb90` (match_eng.cpp): chooses the side's taker for set piece `tipo` (1..=8; 3 corner, 5 penalty, 6/7 free
/// kick) as the highest-scoring of the 20 players in the block (the first tie stays).
///
/// Excluded: position < 0, or marked in `excluidos` (type 5). Position > 10 or no person (+0x6d): position becomes −1.
/// The guarded goalkeeper (0xf59e/0xf5a2) does not take 1, 2, 3, 8, nor 6/7 far from the opposing area.
///
/// Scores: 1 and 2: attribute (0xdd, 0xe9) − 2 × distance to the ball; 3 (corner): the taker designated in the tactic
/// (`stored_taker` on 0xde1d08; 10000/9000, with a random draw on the opposite side) or 0x89 − 0xad/2, × 0.75 (1.25 if
/// negative) with mark 0x40 of the table; 4: 100 with table = 1; 5 (penalty): the human manager's list (10000 − order,
/// `exe::human_manager_get_squad_number_player`) or 0xc9 by age, random draw of the person's +0x5a and +0xb; 6/7 (free kick): near the goal, the designated
/// taker or the person's set-piece ability (+0x29) and 0x109; far away, 0xa1 − distances; 8: 100 − distance.
///
/// Returns the match player; with nobody: 0 with `excluidos` (penalty shoot-out list), otherwise the first of the side
/// on the pitch, or 0 with nobody there.
/// fix (DEFEITOS_DO_ORIGINAL 0x6ceb90): without `excluidos` the original shows an error box and closes the game when
/// nobody may take it (only the goalkeeper is left) and for a type outside 1..=8; and it reads before the block of players
/// for side −1 (a kick-off with nobody).
pub(crate) unsafe extern "thiscall" fn choose_taker(this: usize, side: i8, kind: i8, excluidos: usize) -> usize {
    if !(0..2).contains(&side) {
        return 0;
    }
    let this = Engine(this);
    let f = |p: usize, o: usize| read_f32(p + o) as f64;
    let fixture = this.r#match();
    let (mut melhor, mut melhor_v) = (0usize, -1i16);
    for k in 0..20isize {
        let i = side as isize * 20 + k;
        let j = this.player(side as i8, k as usize);
        let (a7, a8) = (this.ball_x(), this.ball_y());
        if kind == 5 && excluidos != 0 && *((excluidos as isize + i) as *const u8) != 0 {
            continue;
        }
        if j.position() < 0 {
            continue;
        }
        let stored = (side == 0 && j.addr() == this.goalkeeper()) || (side == 1 && j.addr() == this.goalkeeper_side1());
        if stored {
            match kind {
                1 | 2 | 3 | 8 => continue,
                6 | 7 => {
                    let row = if side == 1 { (10..=11).contains(&a8) } else { (0..=1).contains(&a8) };
                    if !((2..=6).contains(&a7) && row) {
                        continue;
                    }
                }
                _ => {}
            }
        }
        if j.position() > 10 || j.player().is_null() {
            j.set_position(-1);
            continue;
        }
        // designated taker in the player’s club tactic
        let designated = |a: i32, b: i32| {
            let away = j.side() != 0;
            let reserve = (read_i8(fixture + (if away { 0x41 } else { 0x40 })) == 0) as i32;
            let club = read_usize(fixture + (if away { 0x20 } else { 0x1c }));
            exe::tactics_get_set_piece_taker(read_usize(G_TACTICS), club, a, b, reserve) == j.staff().addr()
        };
        // near goal: table of ball distances (|a7 - 4|, |a8 - goal line|)
        let table_ball = || {
            let cx = (a7 as i32 - 4).abs() as i8;
            let ax = (a8 as i32 - if side != 0 { 0 } else { 11 }).abs() as i8;
            if (0..=8).contains(&cx) && (0..=11).contains(&ax) {
                distance_table_cell(ax as i32, cx as i32) as f64
            } else {
                read_f32(rdata::F32_1000) as f64
            }
        };
        let attack = if side == 0 { a7 < 4 } else { side == 1 && a7 > 4 };
        let ball_stopped = || {
            let pd = j.player();
            let mut s = (pd.free_kicks() as i16).wrapping_mul(5).wrapping_add((j.moment_flair() as i16).wrapping_mul(2));
            if s <= 0 {
                return s;
            }
            let age = j.staff().age() as i8;
            if age < 20 {
                s = ftol(s as f64 * read_f64(rdata::F64_0_85)) as i16;
            } else if age < 24 {
                s = ftol(s as f64 * read_f64(rdata::F64_0_95)) as i16;
            }
            ftol((pd.current_reputation() as f64 * read_f64(rdata::F64_2_5ENEG_05) + read_f64(rdata::F64_0_75)) * s as f64) as i16
        };
        let far = || {
            let g1 = exe::match_player_distance_to_cell(j, a7, a8);
            let g2 = exe::match_player_distance_to_cell(j, a7, a8);
            ftol(f(j.addr(), match_player::FREE_KICKS) - g2 as f64 * g1 as f64) as i16
        };
        let v: i16 = match kind {
            1 | 2 => ftol(f(j.addr(), if kind == 1 { 0xdd } else { 0xe9 }) - 2.0 * exe::match_player_distance_to_cell(j, a7, a8) as f64) as i16,
            3 => {
                let points = || {
                    let s = ftol(f(j.addr(), match_player::CORNERS) - f(j.addr(), match_player::JUMPING) * read_f32(rdata::F32_0_5) as f64) as i16;
                    if table_a(this.addr(), j.addr()) & 0x40 == 0 {
                        s
                    } else if s > 0 {
                        ftol(s as f64 * read_f64(rdata::F64_0_75)) as i16
                    } else {
                        ftol(s as f64 * read_f64(rdata::F64_1_25)) as i16
                    }
                };
                if attack {
                    if designated(2, 0) { 10000 } else if designated(2, 1) { 9000 } else { points() }
                } else if designated(3, 0) {
                    (10000 - exe::utils_random(1000)) as i16
                } else if designated(3, 1) {
                    (exe::utils_random(500) + 9000) as i16
                } else {
                    points()
                }
            }
            4 => if table_a(this.addr(), j.addr()) == 1 { 100 } else { 0 },
            5 => {
                let block = Engine((this.addr() as isize + 0xd0 * side as isize) as usize);
                let manager = block.side0_manager();
                let n = read_i32(G_STAFF_COUNT);
                let list = !manager.is_null()
                    && (n - 16..n).contains(&*(manager.addr() as *const i32))
                    && (manager.classification() as i8) != 0
                    && exe::human_manager_is_on_holiday(read_usize(G_HUMAN_MANAGER), manager) == 0
                    && (block.side0_manager_tactic_slot() == 0
                        || is_national_team(read_usize(fixture + (if side == 0 { 0x1c } else { 0x20 }))) != 0
                        || exe::human_manager_controls_reserve_team(read_usize(G_HUMAN_MANAGER), block.side0_manager()) != 0)
                    && excluidos == 0;
                if list {
                    let mut v = ftol(f(j.addr(), match_player::PENALTIES) - (j.player().goalkeeper() as i32 * 20 - 20) as f64) as i16;
                    for b in 0..50i32 {
                        if exe::human_manager_get_squad_number_player(read_usize(G_HUMAN_MANAGER), b, block.side0_manager()) == j.staff().addr() {
                            v = 10000 - b as i16;
                            break;
                        }
                    }
                    v
                } else if j.addr() == this.goalkeeper() || j.addr() == this.goalkeeper_side1() {
                    -10000
                } else {
                    let mut s = ftol(f(j.addr(), match_player::PENALTIES)) as i16;
                    if s > 0 {
                        let sheet = j.staff();
                        let age = sheet.age() as i8;
                        if age < 20 {
                            s = ftol(s as f64 * read_f64(rdata::F64_0_35)) as i16;
                        } else if age < 24 {
                            s = ftol(s as f64 * read_f64(rdata::F64_0_75)) as i16;
                        }
                        let b5a = sheet.pressure();
                        if b5a != 0 && exe::utils_random(b5a as i32) == 0 {
                            s = ftol(s as f64 * read_f64(rdata::F64_0_35)) as i16;
                        }
                        s = ftol((j.player().current_reputation() as f64 * read_f64(rdata::F64_2_5ENEG_05) + read_f64(rdata::F64_0_75)) * s as f64) as i16;
                    }
                    s
                }
            }
            6 | 7 => {
                if (2..=6).contains(&a7) {
                    if table_ball() < read_f64(rdata::F64_4_1) {
                        let a = if attack { 0 } else { 1 };
                        if designated(a, 0) { 10000 } else if designated(a, 1) { 9000 } else { ball_stopped() }
                    } else {
                        far()
                    }
                } else if table_ball() < read_f64(rdata::F64_6_1) {
                    ftol(f(j.addr(), match_player::FREE_KICKS) * 2.0 - f(j.addr(), match_player::JUMPING) * read_f32(rdata::F32_0_5) as f64) as i16
                } else {
                    far()
                }
            }
            8 => ftol(read_f32(rdata::F32_100) as f64 - exe::match_player_distance_to_cell(j, a7, a8) as f64) as i16,
            _ => 0,
        };
        if melhor == 0 || v > melhor_v {
            melhor_v = v;
            melhor = j.addr();
        }
    }
    if melhor == 0 && excluidos == 0 {
        melhor = (0..20).map(|k| this.player(side, k)).find(|j| j.position() >= 0).map_or(0, |j| j.addr());
        if melhor != 0 {
            fixed!("0x6ceb90", "side {}: only who may not take set piece {} is on the pitch, and he takes it (the original would close the game)", side, kind);
        }
    }
    melhor
}

/// Updates a player's three reputations (current +8, home +0xa, world +0xc of his person record) after a match from his
/// rating `valor`, weighted by the competition/opponent level and whether it is a national team, his club or a world
/// competition, with per-match change limits and ceilings; writes the new values into `reg` (home, current, world).
pub(crate) unsafe extern "C" fn player_reputation(reg: usize, my: usize, other: usize, fixture: usize, value: f32, alt: u8, bonus: u8) {
    let reg = MatchManager(reg);
    let fixture = Fixture(fixture);
    let my = Club(my);
    let other = Club(other);
    let p = Staff(reg.manager());
    if p.is_null() {
        return;
    }
    let st = p.non_player();
    if st.is_null() {
        return;
    }
    let comp = fixture.competition();
    let mut level: i8 = if read_i32(fixture.addr()) == -2 {
        5
    } else {
        let v = if (fixture.home_side_mark() as i8) != 0 {
            (((other.reputation() as i32) / 500 + (comp.reputation() as i32)) / 2) as i8
        } else {
            comp.reputation() as i8 
        };
        v.min(20)
    };
    let ceiling = |rep: i32, minimum: i8| ((rep / 1000) as i8).wrapping_add(16).max(minimum) as i16;
    let (atual, home, mundo) = ((st.home_reputation() as i32), (st.current_reputation() as i32), (st.world_reputation() as i32));
    let n_home = ceiling(home, 22).wrapping_sub(level as i16);
    let national_team = is_national_team(my.addr()) != 0;
    let club_p = p.nation();
    let (mut f_atual, mut f_mundo) = (2i32, 2i32);
    // simplification: the original also tests match -2 with a non-null +0x53; the last test (+0x53 equal) already covers it
    let n_current: i16 = if national_team || (!comp.is_null() && comp.nation() == club_p) || my.nation() == club_p {
        f_atual = 1;
        ceiling(atual, 22).wrapping_sub(level as i16)
    } else {
        let x = ((0xca - 10 * level as i32) as i16 as i32 + ceiling(atual, 22).wrapping_sub(level as i16) as i32) / 2;
        if (x as i16) < 4 { 4 } else { x as i16 }
    };
    let w30 = fixture.round_name() as u16;
    let w32 = fixture.round_prefix() as u16;
    let n_world: i16 = if national_team {
        f_mundo = 1;
        ceiling(mundo, 21).wrapping_sub(level as i16)
    } else if (fixture.category() as i8) == 8 {
        f_mundo = 1;
        if (0x41f..=0x426).contains(&w32) {
            ceiling(mundo, 21).wrapping_sub(level as i16).wrapping_add(1)
        } else if matches!(w30, 0x78..=0x7c | 0x82..=0x87 | 0x96..=0x9b) {
            level = comp.reputation() as i8;
            ceiling(mundo, 21).wrapping_sub(level as i16)
        } else {
            (0xca - 10 * level as i32) as i16
        }
    } else {
        (0xca - 10 * level as i32) as i16
    };
    let nv = level as i32;
    let dif = (value as f64 - global_stats_ratio(alt != 0)) * read_f32(rdata::F32_1_299999952) as f64;
    let g = (nv as f64 * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_5)) * dif * read_f64(rdata::F64_50);
    let mut new_current = ftol(atual as f64 + g) as i16;
    let mut new_home = ftol(home as f64 + g) as i16;
    let mut new_world = ftol(mundo as f64 + g) as i16;
    if bonus != 0 {
        let mut t = ftol((nv * 250) as f64 * value as f64 / global_stats_ratio(alt != 0));
        if g < read_f32(rdata::F32_0) as f64 {
            t = ftol(t as i16 as f64 * value as f64 / global_stats_ratio(alt != 0));
        }
        let t = t as i16;
        new_home = new_home.max(t);
        new_current = new_current.max(t);
        new_world = new_world.max(t);
    }
    let limit = (nv * 300 + 4000) as i16;
    let k = |r: i32| (read_f64(rdata::F64_2) - r as f64 * read_f64(rdata::F64_0_0001)) as f32;
    let average = |n: i16, r: i32, new: i16| {
        let n = n as i32;
        (((n - 1).wrapping_mul(r).wrapping_add(new as i32) / n) as i16).min(limit.max(r as i16))
    };
    let band = |r: i32, low: f64, high: f64, m: i16| {
        let (rf, mf, k) = (r as f32 as f64, m as f32 as f64, k(r) as f64);
        let lo = rf - k * low;
        let v = if lo > mf {
            lo
        } else {
            let hi = k * high + rf;
            if hi < mf { hi } else { mf }
        };
        ftol(v) as i16
    };
    let r_home = band(home, read_f32(rdata::F32_250) as f64, read_f32(rdata::F32_300) as f64, average(n_home, home, new_home));
    let r_current = band(atual, read_f32(rdata::F32_250) as f64, read_f32(rdata::F32_375) as f64, average(n_current, atual, new_current));
    let r_world = band(mundo, read_f32(rdata::F32_500) as f64, (nv * 100) as f64, average(n_world, mundo, new_world));
    let c = nv.wrapping_mul(400);
    let cap = |x: i32, floor: i32, r: i32| (x.clamp(floor, 10000) as i16).max(r as i16);
    write_i16(reg.addr(), r_home.min(cap(c, 5000, home)).max(1));
    reg.set_manager_home_reputation(r_current.min(cap(c / f_atual, 5000, atual)).max(1));
    reg.set_manager_world_reputation(r_world.min(cap(c / f_mundo, 3000, mundo)).max(1));
}

/// Ratio of the global player stats (G_PLAYER_STATS): +0x20/+0x28 or +0x10/+0x18; zero divisor gives the 0x968998
/// default.
pub(crate) unsafe fn global_stats_ratio(alt: bool) -> f64 {
    let g = read_usize(G_PLAYER_STATS);
    let (a, b) = if alt { (0x20, 0x28) } else { (0x10, 0x18) };
    if read_f64(g + b) == read_f64(rdata::F64_0) {
        read_f64(rdata::F64_6_8)
    } else {
        read_f64(g + a) / read_f64(g + b)
    }
}

/// Match engine: updates the reputation of side `lado`'s club after the match (written to `engine::SIDE_REPUTATION` + 2 x side, 1..10000)
/// as a moving average: the level comes from the competition (+0x69, up to 20, or averaged with the opponent's
/// reputation) and the weight from that level or, for national teams and some international competitions, from the
/// club's reputation. `valor` against the global stats ratio gives the gain (squared when negative); `bonus` allows a
/// minimum from the level.
pub(crate) unsafe extern "C" fn new_reputation(this: usize, side: i8, value: f32, alt: u8, bonus: u8) {
    let this = Engine(this);
    let fixture = Fixture(this.r#match());
    let (meu, outro) = if side != 0 {
        (fixture.away_club(), fixture.home_club())
    } else {
        (fixture.home_club(), fixture.away_club())
    };
    let comp = fixture.competition();
    let rep_of = |c: Club| c.reputation() as i32;
    let mut level: i8 = if *(fixture.addr() as *const i32) == -2 {
        5
    } else {
        let v = if (fixture.home_side_mark() as i8) != 0 {
            ((rep_of(outro) / 500 + comp.reputation() as i32) / 2) as i8
        } else {
            comp.reputation() as i8 
        };
        v.min(20)
    };
    let ceiling = || ((rep_of(meu) / 1000) as i8).wrapping_add(16).max(21) as i16;
    let w30 = fixture.round_name() as u16;
    let w32 = fixture.round_prefix() as u16;
    let n: i16 = if is_national_team(meu.addr()) != 0 {
        ceiling().wrapping_sub(level as i16)
    } else if (fixture.category() as i8) == 8 && (0x41f..=0x426).contains(&w32) {
        ceiling().wrapping_sub(level as i16).wrapping_add(1)
    } else if (fixture.category() as i8) == 8 && matches!(w30, 0x78..=0x7c | 0x82..=0x87 | 0x96..=0x9b) {
        level = comp.reputation() as i8;
        ceiling().wrapping_sub(level as i16)
    } else {
        (0xca - 10 * level as i32) as i16
    };
    let mut f = (value as f64 - global_stats_ratio(alt != 0)) as f32;
    let zero = read_f32(rdata::F32_0) as f64;
    if (f as f64) < zero {
        f = (f.abs() as f64 * f as f64) as f32;
    }
    let rep = rep_of(meu);
    let nv = level as i32;
    let mut new = ftol((nv as f64 * read_f64(rdata::F64_0_5) + read_f64(rdata::F64_5)) * f as f64 * read_f64(rdata::F64_50) + rep as f64) as i16;
    if bonus != 0 {
        let mut t = ftol((nv * 250) as f64 * value as f64 / global_stats_ratio(alt != 0));
        if (f as f64) < zero {
            t = ftol(t as i16 as f64 * value as f64 / global_stats_ratio(alt != 0));
        }
        if t as i16 > new {
            new = t as i16;
        }
    }
    let k = read_f64(rdata::F64_2) - rep as f64 * read_f64(rdata::F64_0_0001);
    let nn = n as i32;
    let mut average = (((nn - 1).wrapping_mul(rep)).wrapping_add(new as i32) / nn) as i16;
    let limit = (nv * 300 + 4000) as i16;
    let maximo = limit.max(rep as i16);
    if average >= maximo {
        average = maximo;
    }
    let delta = ((nv * 5) as f64 * k) as f32;
    let rf = rep as f32;
    let mf = average as f32;
    let low = rf as f64 - delta as f64;
    let v = if low > mf as f64 {
        low
    } else {
        let high = delta as f64 + rf as f64;
        if high < mf as f64 { high } else { mf as f64 }
    };
    let r = (ftol(v) as i16).clamp(1, 10000);
    *((this.addr() as isize + (engine::SIDE_REPUTATION as isize) + 2 * side as isize) as *mut i16) = r;
}

/// for each side and active player whose position has marks 0x10 and 4 in the side's table (`position_byte`), finds the
/// direct marker (`exe::cm3_match_engine_find_marking_target`) and stores his record (`staff()`) in the per-position
/// table (`exe::formation_set_marking_target`). Marker −1 reads the "player" before the block, like the original
/// Original: `individual_marking` (0x6bbf60, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn individual_marking(this: usize) {
    let this = Engine(this);
    for l in 0..2i8 {
        let table = this.addr() + engine::TACTICS + formation_fields::SIZE * l as usize;
        for k in 0..20i8 {
            let p = this.player(l, k as usize);
            let pos = p.position();
            if pos < 0 || exe::formation_get_marking_type(table, pos) & 0x10 == 0 || exe::formation_get_marking_type(table, p.position()) & 4 == 0 {
                continue;
            }
            let mk = exe::cm3_match_engine_find_marking_target(this, l, k) as i8;
            let other = (l == 0) as isize;
            let q = this.player(other as i8, mk as usize);
            exe::formation_set_marking_target(table, p.position(), q.staff().addr() as *const u32);
        }
    }
}

/// Match engine: takes player `j` off the pitch (sending-off or substitution): removes him from his grid cell and
/// undoes his marking links. Unless `modo` = -1, if `modo` = -3 or he is his side's goalkeeper, and he is not a
/// forward, it chooses who takes over his position by score (forwards 70,000, attacking midfielders 50,000, ...; a
/// removed goalkeeper's replacement becomes the side's goalkeeper); a human manager's team only does this automatically
/// under certain settings. No candidate (he was the last on the pitch): `leave_to_quick_simulation`.
pub(crate) unsafe extern "thiscall" fn take_off_pitch(this: usize, j: usize, mode: i8) {
    let j = MatchPlayer(j);
    let position = j.position();
    if position < 0 {
        return;
    }
    leave_cell(j, Engine(this).cell(j.cell_x(), j.cell_y()));
    let marked = (j.addr() + match_player::MARKING_TARGET) as *mut usize;
    if *marked != 0 {
        if exe::match_player_is_marked_by(*marked, j) != 0 {
            exe::match_player_remove_marker(*marked, j);
        }
        *marked = 0;
    }
    if j.marker_count() != 0 {
        let mut i: i8 = 0;
        while i < j.marker_count() {
            let q = *((j.addr() + match_player::MARKERS + 4 * i as usize) as *const usize);
            if *((q + match_player::MARKING_TARGET) as *const usize) == j.addr() {
                *((q + match_player::MARKING_TARGET) as *mut usize) = 0;
            }
            i += 1;
        }
        j.set_marker_count(0);
    }
    if mode == -1 {
        return;
    }
    if mode != -3 && j.addr() != *((this + engine::GOALKEEPER_SIDE1) as *const usize) && j.addr() != *((this + engine::GOALKEEPER) as *const usize) {
        return;
    }
    if match_player_position(j) & 0x40 != 0 || match_player_position(j) & 0x20 != 0 {
        return;
    }
    let side_j = j.side();
    let block_manager = this as isize + 208 * side_j as isize;
    let tec = Staff(*((block_manager + engine::SIDE0_MANAGER as isize) as *const usize));
    if !tec.is_null() {
        let npes = *(G_STAFF_COUNT as *const i32);
        let id = *(tec.addr() as *const i32);
        let manager = *(G_HUMAN_MANAGER as *const usize);
        if id >= npes - 16 && id < npes && (tec.classification() as i8) != 0 && exe::human_manager_is_on_holiday(manager, tec) == 0 {
            if *((block_manager + engine::SIDE0_MANAGER_TACTIC_SLOT as isize) as *const u8) == 0 {
                return;
            }
            let fixture = *((this + engine::MATCH) as *const usize);
            let club = *((fixture + if side_j == 0 { 0x1c } else { 0x20 }) as *const usize);
            if exe::database_is_national_team(club) != 0 {
                return;
            }
            if exe::human_manager_controls_reserve_team(manager, *((block_manager + engine::SIDE0_MANAGER as isize) as *const usize)) != 0 {
                return;
            }
        }
    }
    let mut best: i32 = -10000;
    let mut chosen = 0usize;
    for k in 0..20usize {
        let q = Engine(this).player(side_j, k).addr();
        if read_i8(q + match_player::POSITION) < 0 || q == j.addr() {
            continue;
        }
        if chosen != 0 && (match_player_position(MatchPlayer(q)) & 1 != 0 || match_player_position(MatchPlayer(q)) & 4 != 0 || match_player_position(MatchPlayer(q)) & 2 != 0) {
            continue;
        }
        let r = match_player_position(MatchPlayer(q));
        let mut v: i32 = if r & 0x40 != 0 {
            70000
        } else if r & 0x20 != 0 {
            50000
        } else if r & 0x10 != 0 {
            15000
        } else {
            -5000
        };
        if r & 0x80 != 0 || r & 0x800 != 0 {
            v += 5000;
        }
        if v > best || chosen == 0 {
            best = v;
            chosen = q;
        }
    }
    if chosen == 0 {
        return leave_to_quick_simulation(Engine(this), side_j);
    }
    *((chosen + match_player::POSITION) as *mut i8) = position;
    if match_player_position(j) == 1 {
        let field = if side_j == 0 { 0xf59e } else { 0xf5a2 };
        *((this + field) as *mut usize) = chosen;
    }
}

/// Match engine: returns the direct marker of player `k` of side `lado_b` (index in the other side's block; 0xff for a
/// goalkeeper or a player off the pitch). First looks for the opponent in the mirrored role (defender vs forward, etc.)
/// and mirrored flank; if none, takes the nearest by the distance table using the mirrored formation position.
pub(crate) unsafe extern "thiscall" fn direct_marker(this: usize, side_b: i8, k: i8) -> u8 {
    let p = Engine(this).player(side_b, k as usize);
    if p.position() < 0 || match_player_position(p) & 1 != 0 {
        return 0xff;
    }
    let other = (side_b == 0) as i8;
    let rp = match_player_position(p);
    let rpl = rp as u8;
    for k2 in 0..20usize {
        let q = Engine(this).player(other, k2).addr();
        if read_i8(q + match_player::POSITION) < 0 {
            continue;
        }
        let rq = match_player_position(MatchPlayer(q));
        let rql = rq as u8;
        if (rpl & 6 != 0 && rql & 0x40 == 0)
            || (rpl & 8 != 0 && rql & 0x20 == 0)
            || (rpl & 0x10 != 0 && rql & 0x10 == 0)
            || (rpl & 0x20 != 0 && rql & 8 == 0)
            || (rpl & 0x40 != 0 && rql & 6 == 0)
        {
            continue;
        }
        let pairs = [(0x80u16, 0x800u16), (0x100, 0x400), (0x200, 0x200), (0x400, 0x100), (0x800, 0x80)];
        if pairs.iter().any(|&(a, b)| rp & a != 0 && rq & b != 0) {
            return k2 as u8;
        }
    }
    // simplification: in the original sector and side start with stack garbage; they only stay without a value with an invalid mask
    let (mut setor, mut lado_m) = (0u16, 0u16);
    exe::formation_split_position_code(rp as u32, &mut setor, &mut lado_m);
    let row_p: i8 = match setor {
        2 => 0,
        4 => 1,
        8 => 2,
        0x10 => 3,
        0x20 => 4,
        0x40 => 5,
        _ => side_b,
    };
    let column_p: i8 = match lado_m {
        0x80 => 1,
        0x100 => 3,
        0x200 => 4,
        0x400 => 5,
        0x800 => 7,
        _ => 0,
    };
    let (mut linha_q, mut coluna_q) = (row_p, k);
    let mut best = f32::from_bits(0x447a0000); // 1000
    let mut chosen: i8 = -1;
    for k2 in 0..20usize {
        let q = Engine(this).player(other, k2).addr();
        if read_i8(q + match_player::POSITION) < 0 || match_player_position(MatchPlayer(q)) & 1 != 0 {
            continue;
        }
        exe::formation_split_position_code(match_player_position(MatchPlayer(q)) as u32, &mut setor, &mut lado_m);
        linha_q = match setor {
            2 => 6,
            4 => 5,
            8 => 4,
            0x10 => 3,
            0x20 => 2,
            0x40 => 1,
            _ => linha_q,
        };
        coluna_q = match lado_m {
            0x100 => 5,
            0x80 => 7,
            0x200 => 4,
            0x800 => 1,
            0x400 => 3,
            _ => coluna_q,
        };
        let dc = (column_p as i32 - coluna_q as i32).abs() as i8;
        let dr = (row_p as i32 - linha_q as i32).abs() as i8;
        let dist = if (0..=8).contains(&dc) && (0..=11).contains(&dr) {
            read_f32(G_CELL_DISTANCE_TABLE + 4 * (dr as usize * 9 + dc as usize))
        } else {
            read_f32(rdata::F32_1000)
        };
        if chosen == -1 || dist < best {
            best = dist;
            chosen = k2 as i8;
        }
    }
    chosen as u8
}

/// Fills `saida` with fine (27 x 36 grid) positions for drawing the match: the ball cell, and for each side and
/// tactical position the fine x/y, the player's id byte, his role and a presence mark. Each grid cell becomes 3 x 3
/// sub-cells: the ball holder takes the centre, the others draw a random free sub-cell (accepting an occupied one only
/// after 50 tries per occupant); which side places first in each cell is random.
pub(crate) unsafe extern "thiscall" fn fine_positions(this: usize, out: *mut u8) {
    let this = Engine(this);
    if out.is_null() {
        *(G_MOUSE_LEFT_BUTTON_DOWN as *mut u32) = 0;
    }
    *out = this.ball_x() as u8;
    *out.add(1) = this.ball_y() as u8;
    for i in 0..22 {
        *out.add(7 + 6 * i) = 0;
    }
    for x in 0..9i8 {
        for y in 0..12i8 {
            let (bx, by) = (3 * x + 1, 3 * y + 1);
            let cell = this.cell(x, y);
            let mut occupied = [0i8; 9];
            let first = random(2) as i8;
            for side in [first, (first == 0) as i8] {
                let mut k: i8 = 0;
                while k < *cell.count(side) {
                    let Some(p) = cell.occupant(side, k) else {
                        k += 1;
                        continue;
                    };
                    let pos = p.position();
                    if pos < 0 {
                        *(G_MOUSE_LEFT_BUTTON_DOWN as *mut u32) = 0;
                        k += 1;
                        continue;
                    }
                    let owner = this.ball_holder();
                    let (fx, fy) = if p == owner {
                        occupied[4] = 1;
                        (bx, by)
                    } else {
                        let mut attempts: i32 = 0;
                        loop {
                            let r = random(3) as i8;
                            let c = random(3) as i8;
                            attempts += 1;
                            let owner = this.ball_holder();
                            if !owner.is_null() && owner.cell_x() == x && owner.cell_y() == y && r == 1 && c == 1 {
                                continue;
                            }
                            let i = (3 * r + c) as usize;
                            if occupied[i] as i32 > (attempts as i16 as i32) / 50 {
                                continue;
                            }
                            occupied[i] = 1;
                            break (r + bx - 1, c + by - 1);
                        }
                    };
                    let e = out.offset(6 * (pos as isize + 11 * side as isize));
                    *e.add(2) = fx as u8;
                    *e.add(3) = fy as u8;
                    *e.add(4) = *(p.addr() as *const u8);
                    (e.add(5) as *mut u16).write_unaligned(match_player_position(p));
                    *e.add(7) = 1;
                    k += 1;
                }
            }
        }
    }
}

/// `roll_ball` (match_eng.cpp) with the commentary injected: a loose ball rolling. Only with no owner (0xf582), without
/// 0xf57a and with impulse (0x8eaa).
///
/// Stopped play (0x8eb2): zeroes the impulse and 0x8ea9. Otherwise, with impulse 1 the ball only moves if random(1) >=
/// random(2); impulse <= 0 does not move.
///
/// When it moves, it spends one impulse (and one of 0x8ea9, if any) and takes a step by the direction (0x8ed8,
/// degrees): (220, 320) x - 1; (40, 140) x + 1; (130, 230) y - 1; below 50 or above 310, y + 1. Off the pitch (x
/// outside 0..9 or y outside 0..12): ball out (`exe::cm3_match_engine_ball_out_of_play`) on the side of 0x8eab.
pub(crate) unsafe fn roll_loose_ball_with(this: Engine, call: AddEventCall) {
    if !this.ball_holder().is_null() || this.set_piece_taker() != 0 || this.ball_roll() == 0 {
        return;
    }
    if this.restart_type() != restart::OPEN_PLAY {
        this.set_ball_roll(0);
        this.set_ball_height(ball_height::ON_GROUND);
        return;
    }
    let v = this.ball_roll();
    let anda = if v >= 2 {
        true
    } else if v <= 0 {
        false
    } else {
        let a = random(v as i32 * v as i32);
        a >= random(2)
    };
    if anda {
        this.set_ball_roll(v.wrapping_sub(1));
        if this.ball_height() != ball_height::ON_GROUND {
            this.set_ball_height((this.ball_height()).wrapping_sub(1));
        }
        let dir = this.ball_direction() as i16;
        if dir > 0xdc && dir < 0x140 {
            this.set_ball_x((this.ball_x()).wrapping_sub(1));
        } else if dir > 0x28 && dir < 0x8c {
            this.set_ball_x((this.ball_x()).wrapping_add(1));
        } else if dir > 0x82 && dir < 0xe6 {
            this.set_ball_y((this.ball_y()).wrapping_sub(1));
        } else if dir < 0x32 || dir > 0x136 {
            this.set_ball_y((this.ball_y()).wrapping_add(1));
        }
    }
    let (x, y) = (this.ball_x(), this.ball_y());
    if x < 0 || y < 0 || x >= 9 || y >= 12 {
        ball_out_with(this, this.last_possession_side() as u8, call);
    }
}

/// loose ball (no owner at 0xf582, no 0xf57a) with momentum (0x8eaa). Play stopped: clears the momentum and 0x8ea9.
/// Momentum 1 only moves if draw(1) ≥ draw(2); momentum ≤ 0 does not move. When it moves, it spends one momentum (and
/// one of 0x8ea9) and takes a step along direction 0x8ed8: (220, 320) x − 1, (40, 140) x + 1, (130, 230) y − 1, below
/// 50 or above 310 y + 1. Out of the pitch: ball out (`exe::cm3_match_engine_ball_out_of_play`) for the side in 0x8eab
/// Original: `roll_ball` (0x6bbe40, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn roll_ball(this: usize) {
    roll_loose_ball_with(Engine(this), &mut |t, a| add_match_event(t, a))
}

/// who kicks off (`possession_side()`; outside 0..=1, side 0), ball at the centre (4, 5 or 6); every active player goes
/// to their formation square (table 0xf56e + 0x9e for side 0 or 0xf572 + 0xa6 for side 1, 216 bytes per position; low
/// nibble x, high nibble y, clamped to their own half) through `exe::match_player_move_to_grid_cell` and faces forward
/// (`exe::match_player_set_facing_direction`). On the kicking side, the player closest to the ball (a position > 10
/// becomes −1) takes the ball (`take_ball`) and faces the square computed from the last formation square used (same
/// point: the low byte of `ball_direction()`, sign-extended). With nobody available, it sets byte 0 of the engine
/// Original: `kick_off` (0x6c51e0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn kick_off(this: usize) {
    let this = Engine(this);
    let mut sai = this.possession_side();
    if !(0..=1).contains(&sai) {
        sai = 0;
    }
    this.set_possession_side(-1);
    this.set_ball_x(4);
    this.set_ball_y(if sai == 0 { 5 } else { 6 });
    // simplification: in the original x and y start with stack garbage; they are only read after some active one
    let (mut x, mut y) = (0i8, 0i8);
    for l in 0..2i8 {
        for k in 0..20 {
            let p = this.player(l, k).addr();
            let pos = read_i8(p + match_player::POSITION) as isize;
            if pos < 0 {
                continue;
            }
            let (table, campo) = if read_i8(p + match_player::SIDE) == 1 { (0xf572, 0xa6) } else { (0xf56e, 0x9e) };
            let home = *((*((this.addr() + table) as *const usize) as isize + 216 * pos + campo) as *const u8);
            x = (home & 0xf) as i8;
            y = (home >> 4) as i8;
            if read_i8(p + match_player::SIDE) == 1 {
                if y < 6 {
                    y = 6;
                }
            } else if y >= 6 {
                y = 5;
            }
            exe::match_player_move_to_grid_cell(p, x, y);
            if l == 0 {
                exe::match_player_set_facing_direction(p, x, y, 4, if y < 9 { y + 3 } else { 11 });
            } else {
                exe::match_player_set_facing_direction(p, x, y, 4, if y > 3 { y - 3 } else { 0 });
            }
        }
    }
    let mut best = f32::from_bits(0x461c4000); // 10000
    let mut chosen = 0usize;
    for k in 0..20 {
        let p = this.player(sai, k).addr();
        let pos = read_i8(p + match_player::POSITION);
        if pos < 0 {
            continue;
        }
        if pos > 10 {
            *((p + match_player::POSITION) as *mut i8) = -1;
            continue;
        }
        if *((p + match_player::ENGINE) as *const usize) == 0 {
            continue;
        }
        let d = match_player_distance_to_cell(p, this.ball_x(), this.ball_y());
        if d < best {
            best = d;
            chosen = p;
        }
    }
    if chosen == 0 {
        *(this.addr() as *mut u8) = 1;
        return;
    }
    exe::match_player_take_possession(chosen);
    let dx = 4i8.wrapping_sub(x);
    let dy = if sai == 0 { 11i8.wrapping_sub(y) } else { y.wrapping_neg() };
    let v = if dx == 0 && dy == 0 {
        this.ball_direction()
    } else {
        *((GLOBAL_TABLE as isize + 2 * (dx as isize * 24 + dy as isize)) as *const u16)
    };
    *((chosen + match_player::FACING) as *mut i16) = v as u8 as i8 as i16;
}

/// Multiplies v by the float constant of the first rule (>, <, always) that matches attribute x, optionally rounding to
/// f32 as the original's fld/fmul/fstp.
pub(crate) unsafe fn apply_attribute_step(v: f64, x: i8, rules: &[(char, i8, usize)], arredondar: bool) -> f64 {
    for &(op, lim, k) in rules {
        let vale = match op {
            '>' => x > lim,
            '<' => x < lim,
            _ => true,
        };
        if vale {
            if k == 0 {
                return v;
            }
            let n = v * read_f32(k) as f64;
            return if arredondar { n as f32 as f64 } else { n };
        }
    }
    v
}

/// If random(person attribute 0x21) < random(20), multiplies v by 0x96d248 (rounded to f32).
pub(crate) unsafe fn luck_multiplier(v: f64, person: PlayerSheet) -> f64 {
    let a = random(person.consistency() as i32);
    if a < random(0x14) {
        (v * read_f32(rdata::F32_0_75) as f64) as f32 as f64
    } else {
        v
    }
}

/// Multiplies a signed engine word by k and stores the truncated result in another engine word.
pub(crate) unsafe fn scale_engine_word(this: Engine, source: usize, k: f64, target: usize) {
    let v = read_i16(this.addr() + source) as f64;
    write_i16(this.addr() + target, ftol(v * k) as i16);
}

/// Computes a side's team strength in seven words (`engine::TEAM_STRENGTH` ... +0x1f2, step 4, + 2 x side) by summing over the 20
/// players of the block: wear, components combining the player's float attributes adjusted by his player data and
/// rolls, and per tactical role adjustments; then competition, club reputation and side adjustments. A player without
/// person (+0x69) clears the mouse-button global and aborts (the original shows an error box).
pub(crate) unsafe extern "thiscall" fn team_strength(this: usize, side_b: i8) {
    let this = Engine(this);
    let w = |o: usize| (this.addr() as isize + o as isize + 2 * side_b as isize) as *mut i16;
    for o in (0x1da..=0x1f2).step_by(4) {
        *w(o) = 0;
    }
    let f = |p: usize, o: usize| read_f32(p + o) as f64;
    let (k898, k8a8) = (read_f64(rdata::F64_0_01), read_f64(rdata::F64_100));
    let (cinquenta, meio) = (read_f32(rdata::F32_50) as f64, read_f32(rdata::F32_0_5) as f64);
    for k in 0..20 {
        let p = this.player(side_b, k).addr();
        if read_i8(p + match_player::POSITION) < 0 {
            continue;
        }
        if read_usize(p + match_player::STAFF) == 0 {
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            return;
        }
        let person = PlayerSheet(read_usize(p + match_player::PLAYER));
        exe::match_player_drain_stamina(p, (30 - person.stamina() as i32) as f32, -1);
        let role = match_player_position(MatchPlayer(p)) as u8;
        let palavra5 = |pe: usize| read_i16(pe + 5) as f64;
        // S: shooting and finishing
        let mut s = ((((((f(p, match_player::TACKLING) + f(p, match_player::POSITIONING)) + f(p, match_player::PACE)) + f(p, match_player::ANTICIPATION)) + cinquenta) * meio + read_f32(rdata::F32_48) as f64)
            + f(p, match_player::STAMINA) * k898
            - k8a8) as f32 as f64;
        if !person.is_null() {
            let t = (person.leadership() >> 2) as f64 + s;
            let kw = if role & 4 != 0 || role & 2 != 0 {
                0x967880
            } else if role & 8 != 0 {
                0x96d3c0
            } else {
                0x967898
            };
            s = (palavra5(person.addr()) * read_f64(kw) + t) as f32 as f64;
            let default = [('>', 15, 0x96d3b8), ('<', 6, 0x96b014), ('<', 10, 0x96d3b4)];
            let strong = [('>', 15, 0x96d3b0), ('<', 6, 0x96b014), ('<', 10, 0x96d3b4)];
            s = apply_attribute_step(s, person.marking(), &default, true);
            s = apply_attribute_step(s, person.stamina(), &[('>', 15, 0x96d3b8), ('<', 6, 0x96a32c), ('<', 10, 0x96b014)], true);
            s = apply_attribute_step(s, person.work_rate(), &strong, true);
            s = apply_attribute_step(s, person.tackling(), &default, true);
            s = apply_attribute_step(s, person.anticipation(), &default, true);
            s = apply_attribute_step(s, person.jumping(), &strong, true);
            s = apply_attribute_step(s, person.heading(), &strong, true);
            let sum = person.player_pace().wrapping_add(person.acceleration());
            s = apply_attribute_step(s, sum, &[('>', 0x23, 0x96d3b0), ('<', 10, 0x96a32c), ('<', 0x14, 0x96d3b4)], true);
            s = luck_multiplier(s, person);
        }
        // T2
        let mut t2 = ((((((f(p, match_player::VISION) * 2.0 + f(p, match_player::PASSING) * 2.0) + f(p, match_player::FLAIR)) + f(p, match_player::HEADING)) + f(p, match_player::CROSSING) * read_f64(rdata::F64_1_5)) + read_f64(rdata::F64_50))
            * read_f64(rdata::F64_0_5)
            + f(p, match_player::STAMINA) * k898
            + read_f64(rdata::F64_57)
            - k8a8) as f32 as f64;
        if !person.is_null() {
            let kw = if role & 0x40 != 0 {
                0x967880
            } else if role & 0x20 != 0 {
                0x96d3a0
            } else if role & 0x10 != 0 {
                0x96d398
            } else if role & 8 != 0 {
                0x96a740
            } else {
                0x967898
            };
            t2 = (palavra5(person.addr()) * read_f64(kw) + t2) as f32 as f64;
            t2 = apply_attribute_step(t2, person.work_rate(), &[('>', 15, 0x96d3b8), ('<', 6, 0x96d394)], true);
            t2 = apply_attribute_step(t2, person.stamina(), &[('>', 15, 0x96d3b0), ('<', 6, 0x96b014)], true);
            t2 = apply_attribute_step(t2, person.one_on_ones(), &[('>', 15, 0x96a33c), ('<', 6, 0x96a32c)], true);
            let three = [('>', 15, 0x96d390), ('<', 6, 0x96d38c), ('<', 10, 0x96d394)];
            t2 = apply_attribute_step(t2, person.passing(), &three, true);
            t2 = apply_attribute_step(t2, person.vision(), &three, true);
            let sum = person.technique().wrapping_add(person.player_pace()).wrapping_add(person.dribbling()).wrapping_add(person.acceleration());
            t2 = apply_attribute_step(t2, sum, &[('>', 0x4b, 0x96d388), ('>', 0x41, 0x96d3b8), ('>', 0x32, 0x96d3b0), ('>', 0x23, 0), ('>', 0x19, 0x96d3b4), ('*', 0, 0x96d394)], true);
            t2 = apply_attribute_step(t2, person.anticipation(), &[('>', 15, 0x96a33c), ('<', 10, 0x96b014), ('<', 6, 0x96a32c)], true);
            t2 = apply_attribute_step(t2, person.movement(), &[('>', 15, 0x96d3b8), ('<', 6, 0x96b014), ('<', 10, 0x96d3b4)], true);
            t2 = apply_attribute_step(t2, person.teamwork(), &[('>', 15, 0x96d3b0), ('<', 10, 0x96b014), ('<', 5, 0x96a32c)], true);
            t2 = luck_multiplier(t2, person);
        }
        // T3
        let k940 = read_f64(rdata::F64_1_5);
        let soma3 = (((f(p, match_player::DRIBBLING) + f(p, match_player::ACCELERATION)) + f(p, match_player::MOVEMENT) * k940) + f(p, match_player::FINISHING) * 2.0) + f(p, match_player::ANTICIPATION) * k940;
        let mut t3 = ((((soma3 + f(p, match_player::HEADING)) + f(p, match_player::PACE)) + read_f64(rdata::F64_50)) * read_f64(rdata::F64_0_5)
            + f(p, match_player::STAMINA) * k898
            + read_f64(rdata::F64_76)
            - k8a8) as f32 as f64;
        if !person.is_null() {
            let kw = if role & 0x40 != 0 {
                0x968918
            } else if role & 0x20 != 0 {
                0x96d378
            } else if role & 0x10 != 0 {
                0x96d1e0
            } else if role & 8 != 0 {
                0x96d370
            } else {
                0x967898
            };
            // in st0, without storing as float between the steps
            let mut v = palavra5(person.addr()) * read_f64(kw) + t3;
            let strong = [('>', 15, 0x96d3b0), ('<', 6, 0x96b014), ('<', 10, 0x96d3b4)];
            v = apply_attribute_step(v, person.work_rate(), &strong, false);
            v = apply_attribute_step(v, person.stamina(), &strong, false);
            v = apply_attribute_step(v, person.one_on_ones(), &[('>', 15, 0x96d3b8), ('>', 10, 0x96d3b0), ('<', 6, 0x96d394)], false);
            v = apply_attribute_step(v, person.long_shots(), &[('>', 15, 0x96d368), ('>', 10, 0x96d3b0), ('<', 6, 0x96d3b4)], false);
            let sum = person.player_pace().wrapping_add(person.dribbling()).wrapping_add(person.acceleration()).wrapping_add(person.technique());
            v = apply_attribute_step(v, sum, &[('>', 0x4b, 0x96d388), ('>', 0x41, 0x96d3b8), ('>', 0x32, 0x96d3b0), ('<', 10, 0x96d320), ('<', 0x19, 0x96d364), ('*', 0, 0x96b014)], false);
            t3 = v as f32 as f64;
            t3 = apply_attribute_step(t3, person.anticipation(), &[('>', 15, 0x96d388), ('<', 6, 0x96a32c), ('<', 10, 0x96d360)], true);
            t3 = apply_attribute_step(t3, person.movement(), &[('>', 15, 0x96d388), ('>', 10, 0x96d3b0), ('<', 6, 0x96d394)], true);
            t3 = apply_attribute_step(t3, person.technique(), &[('>', 15, 0x96d3b8)], true);
            t3 = luck_multiplier(t3, person);
        }
        // C1, C4 (stays in the x87, without rounding), C5, C6
        let c1 = ((((f(p, match_player::REFLEXES) + f(p, match_player::POSITIONING)) + f(p, match_player::HANDLING)) + cinquenta) * meio + cinquenta + f(p, match_player::STAMINA) * k898 - k8a8) as f32 as f64;
        let v4d = f(p, match_player::STAMINA);
        let c = exe::match_player_get_foul_chance(p, 0) as i8 as f64;
        let c4 = ((c + f(p, match_player::AGGRESSION)) + cinquenta) * meio + cinquenta + v4d * k898 - k8a8;
        let a = f(p, match_player::JUMPING) + f(p, match_player::POSITIONING);
        let dd = v4d * k898;
        let c5 = (((a + f(p, match_player::HEADING)) + cinquenta) * meio + cinquenta + dd - k8a8) as f32 as f64;
        let c6 = (((a + f(p, match_player::HANDLING)) + cinquenta) * meio + cinquenta + dd - k8a8) as f32 as f64;
        // role: (discount at 0x35, threshold, factors of S, T2, T3, C1, C4, C5, C6; 0 = absent term)
        let (desconto, limiar, ks): (i16, usize, [usize; 7]) = if role & 1 != 0 {
            (3, 0x96d35c, [0x96d330, 0, 0, 1, 0x967880, 0, 0x96d330])
        } else if role & 2 != 0 {
            (13, 0x96d358, [0x9689b8, 0x968918, 0x967880, 0x9689e0, 0x968968, 0x969040, 0x968968])
        } else if role & 4 != 0 {
            (13, 0x96d358, [1, 0x968f20, 0x967880, 0x968918, 0x968968, 0x969040, 0x968968])
        } else if role & 8 != 0 {
            (12, 0x96d354, [0x969520, 0x96d328, 0x96d340, 0x968f20, 0x968968, 0x969040, 0x968968])
        } else if role & 0x10 != 0 {
            (8, 0x96d350, [0x968e00, 0x969040, 0x96d338, 0x967888, 0x968968, 0x969040, 0x968968])
        } else if role & 0x20 != 0 {
            (11, 0x96d34c, [0x968f20, 0x968978, 0x9689d0, 0x968a98, 0x968968, 0x969040, 0x969510])
        } else if role & 0x40 != 0 {
            (0x19, 0x96d348, [0x967888, 0x968f88, 0x968940, 0x968a98, 0x968968, 0x968940, 0x968918])
        } else {
            continue;
        };
        let p35 = (p + match_player::MATCH_RATING) as *mut i16;
        let v = (*p35).wrapping_sub(desconto);
        *p35 = if v as f64 <= read_f32(limiar) as f64 { v.wrapping_add(5) } else { v.wrapping_sub(5) };
        let parcelas = [s, t2, t3, c1, c4, c5, c6];
        for (i, &kk) in ks.iter().enumerate() {
            if kk == 0 {
                continue;
            }
            // 1: no factor (S of role 4); C1 of role 1 counts double
            let x = match (kk, i) {
                (1, 3) => parcelas[3] + parcelas[3],
                (1, _) => parcelas[i],
                _ => parcelas[i] * read_f64(kk),
            };
            *w(0x1da + 4 * i) = (*w(0x1da + 4 * i)).wrapping_add(ftol(x) as i16);
        }
    }
    let fixture = Fixture(this.r#match());
    // by competition (reads side 0’s word, writes the side’s one)
    if !fixture.is_null() {
        let club = fixture.home_club();
        let game = fixture.competition();
        if !club.is_null() && !game.is_null() {
            let comp = club.nation().addr();
            if game.nation().addr() == comp && comp != 0 {
                let id = read_u32(comp);
                let g = |a: usize| read_u32(a);
                let k = if id == g(KEY_NATION_GERMANY) || id == g(KEY_NATION_SCOTLAND) || id == g(KEY_NATION_BELGIUM) {
                    0x96d390
                } else if id == g(KEY_NATION_SWEDEN) {
                    0x96b010
                } else if id == g(KEY_NATION_NORWAY) || id == g(KEY_NATION_ENGLAND) {
                    0x96d3b8
                } else if id == g(KEY_NATION_HOLLAND) || id == g(KEY_NATION_DENMARK) || id == g(KEY_NATION_PORTUGAL) || id == g(KEY_NATION_FRANCE) {
                    0x96a33c
                } else {
                    0
                };
                if k != 0 {
                    *w(engine::TEAM_STRENGTH_2) = ftol((this.team_strength_2() as i16) as f64 * read_f32(k) as f64) as i16;
                }
            }
        }
    }
    *w(engine::TEAM_STRENGTH_2) = ftol(*w(engine::TEAM_STRENGTH_2) as f64 * read_f32(rdata::F32_1_049999952) as f64) as i16;
    *w(engine::TEAM_STRENGTH + 0x8) = ftol(*w(engine::TEAM_STRENGTH + 0x8) as f64 * read_f32(rdata::F32_1_019999981) as f64) as i16;
    let game = fixture.competition();
    let aplica = if game.is_null() {
        true
    } else {
        let who = read_usize(G_FRIENDLY);
        if who == 0 {
            false
        } else {
            let f: unsafe extern "thiscall" fn(usize, usize) -> i32 = core::mem::transmute(FN_FRIENDLY_IS_FRIENDLY_COMPETITION);
            f(who, game.addr()) != 0
        }
    };
    if aplica {
        *w(engine::TEAM_STRENGTH_2) = ftol((this.team_strength_2() as i16) as f64 * read_f32(rdata::F32_1_100000024) as f64) as i16;
    }
    let (home, away) = (fixture.home_club(), fixture.away_club());
    if !home.is_null() && !away.is_null() && home.reputation() < 0x9c4 {
        *w(engine::TEAM_STRENGTH_2) = ftol(*w(engine::TEAM_STRENGTH_2) as f64 * read_f32(rdata::F32_1_039999962) as f64) as i16;
        *w(engine::TEAM_STRENGTH + 0x8) = ftol(*w(engine::TEAM_STRENGTH + 0x8) as f64 * read_f32(rdata::F32_1_149999976) as f64) as i16;
    }
    if fixture.is_null() || home.is_null() || away.is_null() {
        return;
    }
    let dif = (home.reputation()).wrapping_sub(away.reputation());
    let (kf88, kafa8) = (read_f64(rdata::F64_1_02), read_f64(rdata::F64_1_01));
    if side_b == 0 {
        if dif > 1000 {
            scale_engine_word(this, 0x1de, kf88, 0x1de);
            scale_engine_word(this, 0x1e2, kf88, 0x1e2);
            scale_engine_word(this, 0x1da, kf88, 0x1da);
        } else if dif > -250 {
            scale_engine_word(this, 0x1de, kf88, 0x1de);
            scale_engine_word(this, 0x1e2, kafa8, 0x1e2);
            scale_engine_word(this, 0x1da, kafa8, 0x1da);
        } else {
            scale_engine_word(this, 0x1da, kf88, 0x1da);
            scale_engine_word(this, 0x1de, read_f64(rdata::F64_0_975), 0x1de);
        }
        let (k1e2, k1da) = if dif > 0x4e2 {
            (kf88, read_f64(rdata::F64_1_05))
        } else if dif > 0x2ee {
            (kf88, read_f64(rdata::F64_1_03))
        } else if dif > 0xfa {
            (kafa8, kf88)
        } else {
            return;
        };
        if this.score() == 0 {
            scale_engine_word(this, 0x1e2, k1e2, 0x1e2);
        }
        scale_engine_word(this, 0x1da, k1da, 0x1da);
    } else if side_b == 1 && dif < -750 && this.score_side1() == 0 {
        scale_engine_word(this, 0x1e4, kf88, 0x1e4);
        scale_engine_word(this, 0x1dc, kafa8, 0x1dc);
    }
}

/// `centre_backs_without_conflict` on the side's formation
/// Original: `side_centre_backs_without_conflict` (0x6d5b20, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn side_centre_backs_without_conflict(m: usize, side: i8) -> u8 {
    exe::formation_has_no_wide_defenders(m + if side != 0 { 0xaac5 } else { 0x91e2 })
}

compare_value!(compare_side_centre_backs_without_conflict, side_centre_backs_without_conflict, IDX_SIDE_CENTRE_BACKS_WITHOUT_CONFLICT, (lado: i8) -> u8);

/// 1 with the ball in the top box, −1 in the bottom one, otherwise 0; returns only `al`
/// Original: `ball_goal_end` (0x6d58f0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn ball_goal_end(m: usize) -> i8 {
    let m = Engine(m);
    let row = m.ball_y();
    let column = m.ball_x();
    if (2..=6).contains(&column) {
        if (0..=1).contains(&row) {
            return 1;
        }
        if (10..=11).contains(&row) {
            return -1;
        }
    }
    0
}

/// the abandonment minute × 11 below the clock (16-bit); returns only `al`
/// Original: `match_abandoned` (0x6d5930, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn match_abandoned(m: usize) -> u8 {
    let m = Engine(m);
    let minute = m.abandon_minute();
    if minute == -1 {
        return 0;
    }
    ((minute as i16).wrapping_mul(11) < m.clock()) as u8
}

/// `slots_without_conflict` on the side's formation
/// Original: `side_slots_without_conflict` (0x6d5af0, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn side_slots_without_conflict(m: usize, side: i8) -> u8 {
    exe::formation_has_no_wide_midfield_or_attack(m + if side != 0 { 0xaac5 } else { 0x91e2 })
}

compare_value!(compare_ball_goal_end, ball_goal_end, IDX_BALL_GOAL_END, () -> i8);
compare_value!(compare_match_abandoned, match_abandoned, IDX_MATCH_ABANDONED, () -> u8);
compare_value!(compare_side_slots_without_conflict, side_slots_without_conflict, IDX_SIDE_SLOTS_WITHOUT_CONFLICT, (lado: i8) -> u8);

/// with the day's event list (`engine::EVENT_LIST`) and the match, walks the events (`next_list_item`): 0x82 goes to the global list
/// [0xb67dc8] (0x68d0d0); 0x1e by the score, the clubs' strength and the other side's manager (`exe::non_player_attribute_rating`) marks the
/// event (+0xe, +0xf) or compares it with the club's strength; the others, from the match player (6 by marks
/// +0x24/+0x23; the rest by draw). Then, per side, each player's record (`exe::update_player_reputation_after_match`), the request to leave (event 0xa)
/// and dissatisfaction (event 0xb, rival, favourite/rejected `favourite_of`/`rejected_by`, preferences `exe::staff_dislikes_club`/`exe::staff_favours_club`), and the
/// average rating by minutes (±0.25 home/away) for the reputations (`exe::update_manager_reputation_after_match`, `exe::match_eng_compute_club_reputation`). First routine of the
/// **determinized original**: a side's average with no minutes and 4 bytes of the event built on the stack were
/// garbage; the zeroing at entry leaves them at zero in every mode. Compared through the tape (the record, the
/// reputations and the event copy are units; the event's content is checked)
/// Original: `match_wrap_up` (0x6d1cc0, match_eng.cpp (2.5 KB, called by the engine step 0x6b98c0), cdecl).
pub(crate) unsafe extern "C" fn match_wrap_up(m: usize) {
    match_wrap_up_with(Engine(m), &mut |r, t, a| dispatch_wrap_up_call(r, t, a))
}

/// the player's injury in the match. With more than 3 injuries in the match (`engine::INJURY_COUNT`) draws may avoid it; more than 6,
/// never. Registers it (`register_injury`), marks the culprit (+0x55, -10 at +0x31), takes stamina by severity (above 50: the
/// square; otherwise a draw), writes +0x59 and reduces +0xd5; with no stamina the player leaves, otherwise stops
/// (`exe::match_player_set_action_delay` with 5 or 3) by the person's strength. Compared through the tape when it runs outside another tape (the
/// injury list and the 0x68d0d0 copy); inside, it is a unit
/// Original: `injure` (0x6d0980, match_eng.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn injure(m: usize, kind: u32, chance: u32, p: usize, o: usize) {
    injure_with(Engine(m), kind, chance, MatchPlayer(p), o, &mut |r, t, a| dispatch_injury_list_call(r, t, a))
}

/// The ordering of the day's matches (qsort): competition, record fields and the club name. The order of the day's
/// matches (0x69-byte records): by competition (+4), then `day_match::STAGE_INDEX` (byte), +0x36, +0x38 and +0x34
/// (words) and, when everything ties, by the name of the first club (`day_match::HOME_CLUB` → +0x38) with the text
/// comparison `exe::utils_string_compare` (case-insensitive).
/// Original: `day_match_order` (0x6b6510, match_eng.cpp, cdecl).
pub(crate) unsafe extern "C" fn day_match_order(a: usize, b: usize) -> i32 {
    let d = read_i32(a + 4).wrapping_sub(read_i32(b + 4));
    if d != 0 {
        return d;
    }
    let d = read_i8(a + day_match::STAGE_INDEX) as i32 - read_i8(b + day_match::STAGE_INDEX) as i32;
    if d != 0 {
        return d;
    }
    for o in [0x36, 0x38, 0x34] {
        let d = read_i16(a + o) as i32 - read_i16(b + o) as i32;
        if d != 0 {
            return d;
        }
    }
    let name = |x: usize| read_usize(x + day_match::HOME_CLUB).wrapping_add(0x38);
    exe::utils_string_compare((name(a)) as *const u8, (name(b)) as *const u8, 1, 0)
}

/// The players' order on the engine's turn (qsort): the marked ones first, then by strength. The order of the players
/// on the engine's turn (`G_ACTION_ORDER_MATCH_ENGINE`): with `engine::RESTART_TYPE` set, the one in
/// `engine::BALL_HOLDER` comes first; then the one in `engine::ACTION_FIRST_PLAYER`; the rest by strength
/// (`moment_pace()` + `moment_anticipation()`) × (`effective_ability()` × 0.005 + 0.5) × `stamina()` (f32), truncated,
/// from highest to lowest.
/// Original: `action_order` (0x6bd840, match_eng.cpp, cdecl).
pub(crate) unsafe extern "C" fn action_order(a: *const usize, b: *const usize) -> i32 {
    let (pa, pb) = (*a, *b);
    let local = ACTION_ORDER_ENGINE.with(|e| e.get());
    let m = Engine(if local != 0 { local } else { read_usize(G_ACTION_ORDER_MATCH_ENGINE) });
    if (m.restart_type() as u8) != restart::OPEN_PLAY as u8 {
        let first = m.ball_holder();
        if pa == first.addr() {
            return -1;
        }
        if pb == first.addr() {
            return 1;
        }
    }
    let c = m.action_first_player();
    if c == pa {
        return -1;
    }
    if c == pb {
        return 1;
    }
    let strength = |p: MatchPlayer| {
        let s = p.moment_anticipation() as i32 + p.moment_pace() as i32;
        let w = p.effective_ability() as f64;
        ftol(s as f64 * (w * read_f64(rdata::F64_0_005) + read_f64(rdata::F64_0_5)) * p.stamina() as f64)
    };
    stronger_first(strength(MatchPlayer(pa)), strength(MatchPlayer(pb)))
}

/// The order of two strengths: below 0 when `a` goes first.
/// fix (DEFEITOS_DO_ORIGINAL 0x6bd840): the original subtracts. The difference of two strengths that are garbage may not fit
/// in 32 bits, and with the sign turned the sort walks out of the list.
fn stronger_first(a: i32, b: i32) -> i32 {
    b.checked_sub(a).unwrap_or_else(|| {
        fixed!("0x6bd840", "strengths {} and {} compared, not subtracted", b, a);
        b.cmp(&a) as i32
    })
}

#[cfg(test)]
mod set_piece_tests {
    use super::*;

    /// DEFEITOS_DO_ORIGINAL 0x6ceb90: a corner of side 1 with nobody on the pitch and with its goalkeeper alone there (he may
    /// not take corners), and the taker of side −1.
    #[test]
    fn a_side_without_a_taker_gives_who_is_there_or_nobody() {
        let engine = vec![0u8; 0xf600];
        let m = Engine(engine.as_ptr() as usize);
        unsafe {
            for k in 0..40 {
                m.player(k / 20, k as usize % 20).set_position(-1);
            }
            assert_eq!(choose_taker(m.addr(), 1, 3, 0), 0);
            let keeper = m.player(1, 4);
            keeper.set_position(0);
            write_usize(m.addr() + engine::GOALKEEPER_SIDE1, keeper.addr());
            assert_eq!(choose_taker(m.addr(), 1, 3, 0), keeper.addr());
            assert_eq!(choose_taker(m.addr(), 0, 3, 0), 0);
            assert_eq!(choose_taker(m.addr(), -1, 3, 0), 0);
        }
    }

    /// DEFEITOS_DO_ORIGINAL 0x6bd840: the order of any two strengths is the same whichever comes first.
    #[test]
    fn the_order_of_action_never_turns() {
        let strengths = [i32::MIN, -2_000_000_000, -5, 0, 7, 2_000_000_000, i32::MAX];
        for (i, &a) in strengths.iter().enumerate() {
            for (j, &b) in strengths.iter().enumerate() {
                assert_eq!(stronger_first(a, b).signum(), (j.cmp(&i) as i32), "{a} {b}");
            }
        }
        assert_eq!(stronger_first(3, 10), 7, "what fits is the original's difference");
    }
}

/// Decides whether a context commentary (league race, club news) may play now. Ret 0xc: may context commentary `event`
/// (0x21a3..=0x21af: the league race, the club's recent news) play now for `side`? Outside the range 8000..=0x21e4,
/// already played (table at +0x21e per side) or without a competition (`engine::MATCH` → `competition()`): no. It
/// weighs the aggregate score (`exe::cm3_match_engine_get_goal_margin`), the club's row in the league table
/// (`exe::comp_stats_find_club_entry`: `comp_stats_club::WINNING_RUN`/+0x41 and `comp_stats_club::LOSING_RUN`/+0x55),
/// the minute (`engine::CLOCK` / 11), the club's news in the last 10 or 30 days (`FN_MEDIA_HAS_LOGGED_STORY` on the
/// media `G_MEDIA`) and the average of the side's 20 players (`match_player::MATCH_RATING` of `player(side, k)`, step
/// 0x1be, the marked ones at −0x1c); those in the table write the value into `out`. The events in the range outside the
/// 13 cases: yes.
/// Original: `context_commentary` (0x6d4b70, match_eng.cpp, thiscall).
pub(crate) unsafe extern "thiscall" fn context_commentary(m: usize, side: u32, event: u32, out: *mut i32) -> u32 {
    let m = Engine(m);
    let today = G_CURRENT_DATE;
    let (mut d10, mut d30) = ([0u8; 8], [0u8; 8]);
    exe::date_sub_days(today, (&mut d10) as *mut [u8; 8] as usize, 10);
    exe::date_sub_days(today, (&mut d30) as *mut [u8; 8] as usize, 0x1e);
    let ev = event as u16 as i16 as i32;
    if !(8000..=0x21e4).contains(&ev) {
        return 0;
    }
    let l = side as u8 as i8;
    if *((m.addr() as isize + ((ev + l as i32 * 1000) * 4) as isize - 0x7ae2) as *const u32) != 0 {
        return 0;
    }
    let c = Fixture(m.r#match());
    if (c.competition().addr() as u32) == 0 {
        return 0;
    }
    let (mut home, mut away, mut classificado, mut ida, mut fase3) = (0i8, 0i8, 0u8, 0u8, 0u8);
    let aggregate = aggregate_score(m.addr(), l, &mut home, &mut away, &mut classificado, &mut ida, &mut fase3, 0) as i8 as i32;
    let competition = *((*(G_COMP_OBJECT_TABLE as *const usize)) as *const usize).add(*(c.addr() as *const u32) as usize);
    let club = Club(*((c.addr() + if l != 0 { 0x20 } else { 0x1c }) as *const usize));
    let mut row = 0usize;
    if competition != 0 && *((competition + 8) as *const u32) != 0 {
        row = exe::comp_stats_find_club_entry(*((competition + 8) as *const usize), club);
    }
    let in_competition = || {
        let f: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(FN_COMP_IS_CLUB_STILL_IN_CONTENTION);
        f(competition, club.addr()) != 0
    };
    let news = |kind: u32, data: &[u8; 8]| {
        let f: unsafe extern "thiscall" fn(usize, usize, usize, i32, u32, *const [u8; 8]) -> u32 = core::mem::transmute(FN_MEDIA_HAS_LOGGED_STORY);
        let r = f(*(G_MEDIA as *const usize), 0, club.addr(), -1, kind, data) != 0;
        if r {
            covered!("context news");
        }
        r
    };
    // the average (16 bits) of the side’s marked players; None if there are none
    let average = || {
        let (mut s, mut n) = (0i32, 0i32);
        for k in 0..20 {
            let p = m.player(l as i8, k as usize).addr() + match_player::MATCH_RATING;
            if *((p - 0x1c) as *const i8) < 0 {
                s += core::ptr::read_unaligned(p as *const i16) as i32;
                n += 1;
            }
        }
        if n == 0 { None } else { Some((s / n) as i16) }
    };
    let of_club = || (club.division().addr() as u32) == (c.competition().addr() as u32);
    let of_competition = || club.continental_comp_id() == *(c.addr() as *const u32);
    let minute = m.clock() as i32 / 11;
    // 0x6d587c / 0x6d5704: the table row (+o1, +o2) against random rolls; writes +o2 to `saida`
    let table = |o1: usize, o2: usize| -> u32 {
        if row == 0 || core::ptr::read_unaligned((row + o1) as *const i32) <= random(3) + 1 {
            return 0;
        }
        let value = core::ptr::read_unaligned((row + o2) as *const i32);
        if value <= random(5) + 8 {
            return 0;
        }
        if !out.is_null() {
            *out = value;
        }
        1
    };
    let until_average = |limit: i16| {
        covered!("context average");
        average().is_some_and(|v| v >= limit) as u32
    };
    let end = || average().map_or(1, |v| (v <= 0x1a2b) as u32);
    let nao_trava = if fase3 as i8 != -3 { 3 } else { 0 };
    match ev {
        0x21a3 => {
            if !of_club() || aggregate <= random(3) || !in_competition() {
                return 0;
            }
            if news(0x61, &d10) && average().is_some_and(|v| v > 8000) {
                return 1;
            }
            if news(0x62, &d10) && average().is_some_and(|v| v > 0x1e46) {
                return 1;
            }
            if !news(99, &d10) {
                return 0;
            }
            until_average(0x1d4d)
        }
        0x21a4 | 0x21a5 => {
            if ev == 0x21a4 {
                if !of_competition() || aggregate <= random(nao_trava) {
                    return 0;
                }
            } else if !of_club() || aggregate <= random(3) {
                return 0;
            }
            let (kind, data) = if ev == 0x21a4 { (0x5c, &d30) } else { (0x5f, &d10) };
            if !in_competition() || !news(kind, data) {
                return 0;
            }
            until_average(0x1d4d)
        }
        0x21a6 | 0x21a7 | 0x21a9 => {
            if !of_club() || random(-3) <= aggregate || minute < 0x1f || !in_competition() {
                return 0;
            }
            if minute == 0x1f {
                covered!("context minute 31");
            }
            let tipos: &[u32] = match ev {
                0x21a6 => &[0x3f],
                0x21a7 => &[0x61, 0x62, 0x41, 99],
                _ => &[0x5f, 0x40],
            };
            if !tipos.iter().any(|&t| news(t, &d10)) {
                return 0;
            }
            end()
        }
        0x21a8 => {
            if !of_competition() || random(-nao_trava) <= aggregate || !in_competition() || !news(0x5c, &d30) {
                return 0;
            }
            end()
        }
        0x21aa => {
            if !of_club() || aggregate <= random(3) || minute < 0x1f || !in_competition() {
                return 0;
            }
            if !news(0x3f, &d10) && !news(0x60, &d10) {
                return 0;
            }
            until_average(0x1b59)
        }
        0x21ab => {
            if !of_club() || aggregate <= random(2) + 1 || minute <= 0x1e {
                return 0;
            }
            table(comp_stats_club::WINNING_RUN, 0x41)
        }
        0x21ac | 0x21ad => {
            if !of_club() {
                return 0;
            }
            if ev == 0x21ac {
                if -1 - random(2) <= aggregate {
                    return 0;
                }
            } else if aggregate <= random(3) + 1 {
                return 0;
            }
            if minute < 0x1f {
                return 0;
            }
            table(comp_stats_club::LOSING_RUN, 0x55)
        }
        0x21ae => {
            if !of_club() || random(-3) <= aggregate || minute < 0x1f || (minute > 0x4b && aggregate < -1) {
                return 0;
            }
            table(comp_stats_club::WINNING_RUN, 0x41)
        }
        0x21af => {
            if !of_club() {
                return 0;
            }
            match aggregate {
                -1 if minute > 0x50 => table(comp_stats_club::WINNING_RUN, 0x41),
                -2 if minute > random(10) + 0x46 => table(comp_stats_club::WINNING_RUN, 0x41),
                _ => 0,
            }
        }
        _ => 1,
    }
}

/// the match referee (`engine::REFEREE_ID`, id ≠ −1), except in friendly competitions
/// (`exe::friendly_is_friendly_competition` on `G_FRIENDLY`). Cards (`engine::RED_CARDS` and `engine::RED_CARDS_SIDE1`
/// on both sides) and fouls (`engine::YELLOW_CARDS` and `engine::YELLOW_CARDS_SIDE1`); the grade starts at
/// `engine::REFEREE_RATING` / 1000, loses 2 with more than 2 cards, 1 with 2, gains 1 with none; loses 1 with more than
/// 5 fouls, gains 1 with fewer than 3; below 4 becomes 4 (except 1 in 500), above 8 becomes 8 (except 1 in 25), and
/// stays within 1 to 10. Records through `exe::officialsmanager_record_match_stats` on `G_OFFICIALS_MANAGER` (8-byte
/// record: id, cards, fouls, grade; the 8th byte is stack garbage and is not read). Compared side by side (draws and
/// the referee's record)
/// Original: `referee_grade` (0x6d4a20, match_eng.cpp (336 bytes, called by 0x6b98c0), thiscall).
pub(crate) unsafe extern "thiscall" fn referee_grade(m: usize) {
    let m = Engine(m);
    let referee = m.referee_id();
    if referee == 0 || read_i32(referee) == -1 {
        return;
    }
    let fixture = Fixture(m.r#match());
    if fixture.is_null() {
        return;
    }
    let comp = fixture.competition();
    if comp.is_null() {
        return;
    }
    let amistosos = read_usize(G_FRIENDLY);
    if amistosos != 0 {
        if exe::friendly_is_friendly_competition(amistosos, comp) != 0 {
            covered!("referee rating friendly");
            return;
        }
    }
    let reds = (m.red_cards_side1()).wrapping_add(m.red_cards()) as i8;
    let yellows = (m.yellow_cards_side1()).wrapping_add(m.yellow_cards()) as i8;
    let mut rating = (m.referee_rating() as i32 / 1000) as i8;
    if reds > 2 {
        rating = rating.wrapping_sub(2);
    } else if reds > 1 {
        rating = rating.wrapping_sub(1);
    } else if reds == 0 {
        rating = rating.wrapping_add(1);
    }
    if yellows > 5 {
        rating = rating.wrapping_sub(1);
    } else if yellows < 3 {
        rating = rating.wrapping_add(1);
    }
    if rating < 4 && random(500) != 0 {
        rating = 4;
    } else if rating > 8 && random(0x19) != 0 {
        rating = 8;
    } else if rating < 1 {
        covered!("referee rating minimum");
        rating = 1;
    } else if rating > 10 {
        covered!("referee rating maximum");
        rating = 10;
    }
    let mut r = [0u8; 8];
    r[..4].copy_from_slice(&read_i32(referee).to_le_bytes());
    r[4] = reds as u8;
    r[5] = yellows as u8;
    r[6] = rating as u8;
    // branch desempenho: a match played at once records after all of them, in task order (two matches of a batch may
    // share the referee: the last grade, and the record's other fields, were left to the threads' timing)
    crate::parallel::defer(Box::new(move || unsafe { exe::officialsmanager_record_match_stats(read_usize(G_OFFICIALS_MANAGER), r.as_ptr()) }));
}

/// the match without moves, in periods of two rounds. Per period, the team strength (0x6c0c60) with four pairs clamped
/// between half and double, and the side that starts; per round, three attacks with a duel of an active player, the
/// second and third duel (0x6c2880), the wear (0x6c2750), the other side's cards (0x6c2310; the second yellow sends
/// off, 0x6cda20; more than 4 sent off: abandonment 3-0), the score factor, the contest (0x6c06b0/0x6c07a0/0x6c0a70),
/// the shot (0x6c23f0, 0x6c0890/0x6c0980) and the goal (0x6c2050, keepers `player_table`, commentary 0x1fcc/0x1fcf, or 0x1fce
/// on a missed penalty). At minutes 45/90/105/120 the scores (+0x45/+0x43/+0x47), extra time, golden goal and
/// penalties; the aggregate; the home goal; the injuries (`injure`); the ratings (friendly: by the club's reputation).
/// Used to read high bytes of stack dwords with no value (determinized original). Compared through the tape
/// (commentary, injuries and the player-leaving calls are units)
/// Original: `quick_simulation` (0x6beeb0, match_eng.cpp (6 KB, called by the engine step 0x6b98c0), thiscall).
pub(crate) unsafe extern "thiscall" fn quick_simulation(m: usize) {
    quick_simulation_with(m, &mut |r, t, a| dispatch_tackle_calls(r, t, a))
}

/// Returns the player's entry in the engine's per-side position table (`engine::POSITION_TABLE`, 11 words by tactical position, from the
/// loaded tactic) [inference: the role code of his position; 1 = goalkeeper].
/// Original: `table_a` (0x6c38c0, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn table_a(this: usize, player: usize) -> u16 {
    table_by_position(this, MatchPlayer(player), 0x8ebc)
}

/// Returns the player's value in tactical table B (per-side table of 11 words at engine + 0x8ec4), by his position
/// 0..=10; 0 outside.
/// Original: `table_b` (0x6c38f0, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn table_b(this: usize, player: usize) -> u16 {
    table_by_position(this, MatchPlayer(player), 0x8ec4)
}

/// Distance of row `v` from side `lado`'s line (side 1: engine `engine::OFFSIDE_LINE_SIDE1` - v; otherwise v - engine `engine::OFFSIDE_LINE`) [inference:
/// the side's defensive line].
/// Original: `side_difference` (0x6c4180, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn side_difference(this: usize, side: u8, v: u8) -> u8 {
    let this = Engine(this);
    if side == 1 {
        (this.offside_line_side1() as u8).wrapping_sub(v)
    } else {
        v.wrapping_sub((this.offside_line() as i8) as u8)
    }
}

/// Returns 1 if cell (b, c) lies in the penalty-area zone of side `lado`'s own goal: column b in 2..=6 and row c in
/// 10..=11 for side 1 or 0..=1 for side 0.
/// Original: `band` (0x6cb960, match_eng.cpp).
pub(crate) unsafe extern "stdcall" fn band(side: u8, b: i8, c: i8) -> u8 {
    let target = if side == 1 { 10..=11 } else { 0..=1 };
    ((2..=6).contains(&b) && target.contains(&c)) as u8
}

/// Match engine: returns the direction (angle word from the global direction table) from cell (a, b) to cell (c, d);
/// for the same cell, the current ball direction (`engine::BALL_DIRECTION`).
/// Original: `by_difference` (0x6cb6c0, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn by_difference(this: usize, a: i8, b: i8, c: i8, d: i8) -> u16 {
    let this = Engine(this);
    let (dl, dc) = (c.wrapping_sub(a), d.wrapping_sub(b));
    if dl == 0 && dc == 0 {
        return this.ball_direction();
    }
    *((GLOBAL_TABLE as isize + 2 * (dl as isize * 24 + dc as isize)) as *const u16)
}

/// Match engine: tells whether row `v` is in the final third near the goal side `lado` attacks (side 1: row < 3; side
/// 0: row > 8) [inference].
/// Original: `limit` (0x6cb930, match_eng.cpp).
pub(crate) unsafe extern "stdcall" fn limit(side: u8, v: i8) -> u8 {
    (if side == 1 { v < 3 } else { side == 0 && v > 8 }) as u8
}

/// Match engine: the distance in rows between player `player` (`cell_y()`) and his side's line (`engine::OFFSIDE_LINE`
/// / `engine::OFFSIDE_LINE_SIDE1`) [inference: the defensive/offside line]; 0 for the ball holder
/// (`engine::BALL_HOLDER`).
/// Original: `player_difference` (0x6c4130, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn player_difference(this: usize, player: usize) -> u8 {
    let this = Engine(this);
    let player = MatchPlayer(player);
    if player == this.ball_holder() {
        return 0;
    }
    let v = player.cell_y() as u8;
    if side_of_player(player) == 1 {
        (this.offside_line_side1() as u8).wrapping_sub(v)
    } else {
        v.wrapping_sub((this.offside_line() as i8) as u8)
    }
}

/// Match engine: tells whether player `jogador` is his side's player nearest to the ball (`engine::NEAREST_TO_BALL` / `engine::NEAREST_TO_BALL_SIDE1`); for a
/// goalkeeper, whether the side's goalkeeper is nearest (`engine::GOALKEEPER_NEAREST` / `engine::GOALKEEPER_NEAREST_SIDE1`).
/// Original: `side_byte` (0x6cfda0, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn side_byte(this: usize, player: usize) -> u8 {
    let this = Engine(this);
    let s = side_of_player(MatchPlayer(player));
    if exe::match_player_get_position(player) == 1 {
        if s == 1 {
            return this.goalkeeper_nearest_side1() as u8;
        }
        if s == 0 {
            return (this.goalkeeper_nearest() as i8) as u8;
        }
    }
    let stored = read_usize(this.addr() + if s == 1 { 0xf58a } else { 0xf586 });
    (player == stored) as u8
}

/// Returns 1 if match player `j` can be chosen: not standing on cell (b, c), busy counter `busy()` below 2, neither the
/// ball holder (engine `engine::BALL_HOLDER`) nor the set-piece taker (`engine::SET_PIECE_TAKER`), a nonzero marking
/// rating (`field_by_position`) and no set piece pending (engine `engine::RESTART_TYPE` zero).
/// Original: `can_choose` (0x6bce20, match_eng.cpp).
pub(crate) unsafe extern "thiscall" fn can_choose(this: usize, j: usize, b: i8, c: i8) -> u32 {
    let this = Engine(this);
    let j = MatchPlayer(j);
    if j.is_null() || (j.cell_x() == b && j.cell_y() == c) || j.busy() >= 2 {
        return 0;
    }
    if j == this.ball_holder() || j.addr() == this.set_piece_taker() {
        return 0;
    }
    (exe::match_player_get_marking_rating(j) != 0 && this.restart_type() == restart::OPEN_PLAY) as u32
}

pub(crate) unsafe extern "thiscall" fn compare_remove_from_list(this: usize, target: usize) -> u8 {
    let this = MatchPlayer(this);
    let f = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u8>(IDX_REMOVE_FROM_LIST);
    let n = this.marker_count().max(0) as usize;
    let reg = [(this.addr() + match_player::MARKER_COUNT, 1), (this.addr() + match_player::MARKERS, 4 * n)];
    let (r, x, igual, mo, mr) = crate::comparison::side_by_side(&reg, || f(this.addr(), target), || remove_from_list(this.addr(), target));
    SCOREBOARD.record(igual && r == x, || format!("remove_from_list(n {}) original={} {:x?} rust={} {:x?}", n, r, mo, x, mr));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_take_the_field(this: usize, j: usize) -> u8 {
    let j = MatchPlayer(j);
    let f = original_fn::<unsafe extern "thiscall" fn(usize, usize) -> u8>(IDX_TAKE_THE_FIELD);
    let l = side_of_player(j) as isize;
    let n = *((this as isize + (engine::ON_PITCH_COUNT as isize) + l) as *const i8) as isize;
    let reg = [(j.addr() + match_player::CELL_SLOT, 1), (j.addr() + match_player::CELL_X, 2), ((this as isize + (engine::ON_PITCH_COUNT as isize) + l) as usize, 1), ((this as isize + (engine::ON_PITCH_PLAYERS as isize) + 4 * (n + 11 * l)) as usize, 4)];
    let ((r, _), (x, fix), igual, mo, mr) = crate::comparison::side_by_side(&reg, || (f(this, j.addr()), false), || crate::comparison::with_fix_check(|| take_the_field(this, j.addr())));
    // the fix of the 12th player on the square (0x6cdd00) is not a divergence
    SCOREBOARD.record((igual && r == x) || fix, || format!("take_the_field(side {}, n {}) original={} {:x?} rust={} {:x?}", l, n, r, mo, x, mr));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_choose_standout(this: usize) {
    let this = Engine(this);
    let f = original_fn::<unsafe extern "thiscall" fn(usize)>(IDX_CHOOSE_STANDOUT);
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&[(this.addr() + engine::ADJUSTED_PLAYER_ID, 4)], || f(this.addr()), || choose_standout(this.addr()));
    SCOREBOARD.record(igual, || format!("choose_standout original={:x?} rust={:x?}", mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_choose_by_role_b(this: usize, arg: u32) -> u8 {
    let f = original_fn::<unsafe extern "thiscall" fn(usize, u32) -> u8>(IDX_CHOOSE_BY_ROLE_B);
    let reg = crate::rng::STATE_REGIONS;
    let (r, n, igual, _, _) = crate::comparison::side_by_side(&reg, || f(this, arg), || crate::rng::without_counting(|| choose_by_role_b(this, arg)));
    SCOREBOARD.record(igual && r == n, || format!("choose_by_role_b({:#x}) original={} rust={}", arg, r as i8, n as i8));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_formation_square(this: usize, j: usize, x: *mut u8, y: *mut u8) {
    let this = Engine(this);
    let j = MatchPlayer(j);
    let f = original_fn::<unsafe extern "thiscall" fn(usize, usize, *mut u8, *mut u8)>(IDX_FORMATION_SQUARE);
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&[(x as usize, 1), (y as usize, 1)], || f(this.addr(), j.addr(), x, y), || formation_square(this.addr(), j.addr(), x, y));
    SCOREBOARD.record(igual, || format!("formation_square(8eae {}, side {}, pos {}) original={:x?} rust={:x?}", this.possession_side(), j.side(), j.position(), mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_compute_percentages(this: usize, i: i8) {
    let f = original_fn::<unsafe extern "thiscall" fn(usize, i8)>(IDX_COMPUTE_PERCENTAGES);
    let mut reg = Vec::new();
    for s in [i as isize, 3, 4] {
        for o in [0xf5dd, 0xf609, 0xf5d8, 0xf60e, 0xf613, 0xf5d3, 0xf5ce, 0xf604] {
            reg.push(((this as isize + o + s) as usize, 1));
        }
    }
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&reg, || f(this, i), || compute_percentages(this, i));
    SCOREBOARD.record(igual, || format!("compute_percentages({}) original={:x?} rust={:x?}", i, mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_choose_by_role_c(this: usize, arg: u32, mode: u32) -> u8 {
    let f = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32) -> u8>(IDX_CHOOSE_BY_ROLE_C);
    let reg = crate::rng::STATE_REGIONS;
    let (r, n, igual, _, _) = crate::comparison::side_by_side(&reg, || f(this, arg, mode), || crate::rng::without_counting(|| choose_by_role_c(this, arg, mode)));
    SCOREBOARD.record(igual && r == n, || format!("choose_by_role_c({:#x}, {}) original={} rust={}", arg, mode as u8, r as i8, n as i8));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_apply_to_team(this: usize, j: usize, f: f32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, f32)>(IDX_APPLY_TO_TEAM);
    let reg: Vec<(usize, usize)> = (0..20).map(|k| (Engine(this).player(side_of_player(MatchPlayer(j)), k).addr() + match_player::CONFIDENCE, 4)).collect();
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&reg, || o(this, j, f), || apply_to_team(this, j, f));
    SCOREBOARD.record(igual, || format!("apply_to_team({}) original={:x?} rust={:x?}", f, mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_apply_to_side(this: usize, l: i8, f: f32) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, f32)>(IDX_APPLY_TO_SIDE);
    let reg: Vec<(usize, usize)> = (0..20).map(|k| (Engine(this).player(l, k).addr() + match_player::CONFIDENCE, 4)).collect();
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&reg, || o(this, l, f), || apply_to_side(this, l, f));
    SCOREBOARD.record(igual, || format!("apply_to_side({}, {}) original={:x?} rust={:x?}", l, f, mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_choose_by_condition(this: usize, l: i8, mode: u32) -> u8 {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, u32) -> u8>(IDX_CHOOSE_BY_CONDITION);
    let reg = crate::rng::STATE_REGIONS;
    let (r, n, igual, _, _) = crate::comparison::side_by_side(&reg, || o(this, l, mode), || crate::rng::without_counting(|| choose_by_condition(this, l, mode)));
    SCOREBOARD.record(igual && r == n, || format!("choose_by_condition({}, {}) original={} rust={}", l, mode as u8, r as i8, n as i8));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_engine_decide_foul(this: usize, j: usize, code: u16, kind: *mut u8, value: *mut u8) -> u8 {
    let this = Engine(this);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, usize, u16, *mut u8, *mut u8) -> u8>(IDX_ENGINE_DECIDE_FOUL);
    let mut reg = vec![(this.addr() + engine::REFEREE + 8, 2), (kind as usize, 1), (value as usize, 1), (this.addr() + engine::PENDING_PLAY_KIND, 16)];
    reg.extend(crate::rng::STATE_REGIONS);
    let (r, n, igual, mo, mr) = crate::comparison::side_by_side(&reg, || o(this.addr(), j, code, kind, value), || crate::rng::without_counting(|| engine_decide_foul(this.addr(), j, code, kind, value)));
    SCOREBOARD.record(igual && r == n, || format!("engine_decide_foul original={} {:x?} rust={} {:x?}", r, mo, n, mr));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_choose_by_role_e(this: usize, arg: u32, mode: u32) -> u8 {
    let f = original_fn::<unsafe extern "thiscall" fn(usize, u32, u32) -> u8>(IDX_CHOOSE_BY_ROLE_E);
    let reg = crate::rng::STATE_REGIONS;
    let (r, n, igual, _, _) = crate::comparison::side_by_side(&reg, || f(this, arg, mode), || crate::rng::without_counting(|| choose_by_role_e(this, arg, mode)));
    SCOREBOARD.record(igual && r == n, || format!("choose_by_role_e({:#x}, {}) original={} rust={}", arg, mode as u8, r as i8, n as i8));
    r
}

pub(crate) unsafe extern "thiscall" fn compare_possession_statistic(this: usize, l: i8, window: u8) {
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, u8)>(IDX_POSSESSION_STATISTIC);
    let reg = [(this, 0x230), (this + 0x8d40, 0x260)];
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&reg, || o(this, l, window), || possession_statistic(this, l, window));
    SCOREBOARD.record(igual, || format!("possession_statistic({}, {}) original={:x?} rust={:x?}", l, window, mo, mr));
}

pub(crate) unsafe extern "thiscall" fn compare_match_summary(this: usize, moment: i16) {
    let this = Engine(this);
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i16)>(IDX_MATCH_SUMMARY);
    if is_recording_top_level() {
        call_recording(0x6ce460, this.addr(), [moment as u16 as u32, 0, 0, 0, 0], || {
            o(this.addr(), moment);
            0
        });
        return;
    }
    let mut reg = vec![(this.addr() + engine::PLAYERS, 40 * 0x1be), (this.addr() + 0xf5b0, 0x90)];
    reg.extend(crate::rng::STATE_REGIONS);
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&reg, || o(this.addr(), moment), || crate::rng::without_counting(|| match_summary(this.addr(), moment)));
    SCOREBOARD.record(igual, || format!("match_summary({}) original={:x?} rust={:x?}", moment, mo, mr));
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn compare_trace_move(this: usize, x0: i8, y0: i8, x1: i8, y1: i8, code: i8, a6: u32, a7: u32) -> u8 {
    if is_recording_top_level() {
        // unit of the tape of the pass execution (the only one that calls it); inside, the comparison itself
        let xy = x0 as u8 as u32 | (y0 as u8 as u32) << 8 | (x1 as u8 as u32) << 16 | (y1 as u8 as u32) << 24;
        return call_recording(0x6ccb60, this, [xy, code as u8 as u32, a6, a7, 0], || compare_trace_move(this, x0, y0, x1, y1, code, a6, a7) as u32) as u8;
    }
    use std::sync::atomic::Ordering::Relaxed;
    let o = original_fn::<unsafe extern "thiscall" fn(usize, i8, i8, i8, i8, i8, u32, u32) -> u8>(IDX_TRACE_MOVE);
    TAPE_6CD330.lock().unwrap_or_else(|e| e.into_inner()).clear();
    let tape_lock = core::cell::RefCell::new(Vec::new());
    let sequencia = core::cell::Cell::new(true);
    let reg = crate::rng::STATE_REGIONS;
    let (r, n, igual, mo, mr) = crate::comparison::side_by_side(
        &reg,
        || {
            RECORDING_6CD330.store(true, Relaxed);
            let r = o(this, x0, y0, x1, y1, code, a6, a7);
            RECORDING_6CD330.store(false, Relaxed);
            *tape_lock.borrow_mut() = core::mem::take(&mut *TAPE_6CD330.lock().unwrap_or_else(|e| e.into_inner()));
            r
        },
        || {
            let gravadas = tape_lock.borrow();
            let mut prox = gravadas.iter();
            let n = crate::rng::without_counting(|| {
                trace_line_interception_with(this, x0, y0, x1, y1, code, a6, a7, &mut |l, c, dd, a, t, b| match prox.next() {
                    // the type and a6/a7 only have the low byte (the rest is stack garbage in the original)
                    Some(((gl, gc, gd, ga, gt, gb, 1), gr, depois)) if *gl == l && *gc == c && *gd == dd && *ga as u16 == a as u16 && *gt as u8 == t as u8 && *gb as u8 == b as u8 => {
                        depois.write_back();
                        *gr
                    }
                    _ => {
                        sequencia.set(false);
                        0
                    }
                })
            });
            if prox.next().is_some() {
                sequencia.set(false);
            }
            n
        },
    );
    SCOREBOARD.record(igual && r == n && sequencia.get(), || format!("trace_move({} {} -> {} {}, code {}) original={} rust={} seq={} {:x?} {:x?}", x0, y0, x1, y1, code, r, n, sequencia.get(), mo, mr));
    r
}

pub(crate) unsafe extern "C" fn compare_round_below_1000(v: i32) -> i32 {
    let r = original_fn::<unsafe extern "C" fn(i32) -> i32>(IDX_ROUND_BELOW_1000)(v);
    let n = round_below_1000(v);
    SCOREBOARD.record(r == n, || format!("round_below_1000({:#x}) original={} rust={}", v, r, n));
    r
}

/// The player's value in a table of 11 words (one per side), by the player's position (0..=10).
pub(crate) unsafe fn table_by_position(this: usize, player: MatchPlayer, field: usize) -> u16 {
    let posicao = player.position();
    if !(0..=10).contains(&posicao) {
        return 0;
    }
    let lado = player.side() as isize;
    let table = *((this as isize + field as isize + lado * 4) as *const usize) as *const u16;
    *table.add(posicao as usize)
}

pub(crate) unsafe fn card_regions(engine: usize, j: usize, kind: *mut u8, weight: *mut f32) -> Vec<(usize, usize)> {
    let mut reg = vec![(j, 0x40), (kind as usize, 1), (weight as usize, 4), ((engine as isize + (engine::SIDE_FOUL_TALLY as isize) + 54 * side_of_player(MatchPlayer(j)) as isize) as usize, 1)];
    reg.extend(crate::rng::STATE_REGIONS);
    reg
}

/// The rows of the staff's club in the tactics bank (0x8982b0 for human manager or not).
pub(crate) unsafe fn club_rows(club: usize) -> Vec<(usize, usize)> {
    let taticas = read_usize(G_TACTICS);
    let row: unsafe extern "stdcall" fn(usize, u32) -> i32 = core::mem::transmute(FN_TACTICS_GET_CLUB_TACTICS_INDEX);
    let mut v = Vec::new();
    for human in 0..2u32 {
        let l = if club == 0 || taticas == 0 { -1 } else { row(club, human) };
        if l != -1 {
            v.push((read_usize(taticas + tactics_fields::ROWS).wrapping_add((l as usize).wrapping_mul(0x91)), 0x91));
        }
    }
    v
}

/// Comparison of the set pieces of the 57th batch: whole engine and RNG.
pub(crate) unsafe fn compare_restart(nome: &str, this: usize, o: unsafe extern "thiscall" fn(usize), r: unsafe extern "thiscall" fn(usize)) {
    let mut regions = vec![(this, ENGINE_SIZE), (G_MOUSE_LEFT_BUTTON_DOWN, 4)];
    regions.extend(crate::rng::STATE_REGIONS);
    let (_, _, igual, mo, mr) = crate::comparison::side_by_side(&regions, || o(this), || crate::rng::without_counting(|| r(this)));
    SCOREBOARD.record(igual, || {
        let (a, b) = (&mo.0, &mr.0);
        let dif: Vec<usize> = (0..a.len()).flat_map(|q| (0..a[q].1.len()).filter(move |&i| a[q].1[i] != b[q].1[i]).map(move |i| a[q].0 + i)).take(16).collect();
        format!("{} differences em {:x?}", nome, dif)
    });
}

/// The player of the month of a league from the nation's month ratings, as Russia and Scotland give it inline: the best
/// of the ratings in `comp_key`'s competition with the age limit (−1 none, `exe::month_ratings_find_best_player`) takes
/// `award` with his club's id (0 without a club) and the month and year the ratings cover
/// (`month_ratings_fields::MONTH`, `YEAR`); nobody, nothing.
pub(crate) unsafe fn award_month_best_player(this: usize, award: usize, comp_key: usize, age: i32) {
    let best = exe::month_ratings_find_best_player(read_usize(this + nation_awards_fields::MONTH_RATINGS), read_i32(comp_key), age as u32);
    if best == 0 {
        return;
    }
    let id = read_i32(best);
    let club = staff_at(id as isize).club_job();
    let club_id = if club.is_null() { 0 } else { read_i32(club.addr()) };
    let ratings = read_usize(this + nation_awards_fields::MONTH_RATINGS);
    // the high bytes of the month and year arguments are the registers' (set_winner keeps the low byte and word)
    exe::month_award_set_winner(award, id, club_id, read_u8(ratings + month_ratings_fields::MONTH) as u32, read_u16(ratings + month_ratings_fields::YEAR) as u32);
}

pub(crate) unsafe extern "C" fn compare_glyph_hint_clamp_point_and_shift_companion(h: GlyphHinter, g: HintGlyph, x_axis: i16, limit: i16, p: i16, companion: i16) {
    original_fn::<unsafe extern "C" fn(GlyphHinter, HintGlyph, i16, i16, i16, i16)>(IDX_GLYPH_HINT_CLAMP_POINT_AND_SHIFT_COMPANION)(h, g, x_axis, limit, p, companion)
}
