//! Faster days with the same game (switch 47 `faster_days`, user 2026-12-15: "uitzoeken hoe we dat
//! in het originele spel kunnen bewerkstelligen", and "dit ook doen" for the smaller two). The
//! ideas are the Bosman Edition's (docs/research/2026-12-05-native-shortlist.md, issue 76), on
//! their recompiled build with the same end save:
//! - the candidate loop of `Shortlist_Manager::fill_shortlist_slot` 0x83f3a0 waits on memory: a
//!   prefetch of later candidates' staff, link and contract records (-29 % cycles);
//! - the club loop of `add_player_to_club_shortlists` 0x842c00: a prefetch of later clubs' records
//!   and their managers (-5 %);
//! - `Date::days_since` 0x54cdb0 counts the years between two dates one by one, about 2,000 for a
//!   contract with no end date (year 0): counted in one step here (-2 to -3 %).
//! A prefetch reads nothing into the game and writes nothing; the date count gives the same
//! answer and leaves the same static date. Not yet measured on the original exe.

const STAFF: usize = 0xae23bc; // staff records, 0x6e bytes each
const LINKS: usize = 0xae2d0c; // contract links, 0x4f bytes each, the first i32 the contract
const STAFF_COUNT: usize = 0xae2364;
const CONTRACTS: usize = 0xae1050; // [[CONTRACTS]] + link * 0x50
const CLUBS: usize = 0xae23b4; // club records, 0x245 bytes each
const CLUB_COUNT: usize = 0xae235c;
const NEAR: usize = 4;
const FAR: usize = 8;

/// A loop head moved into a stub: where, its original bytes (whole instructions, at least 5),
/// the code that pushes the call's arguments after `pushad` (esp then 0x20 lower), how many.
struct Head {
    at: usize,
    original: &'static [u8],
    pushes: &'static [u8],
    args: u8,
}

/// The candidate loop head 0x83fa25 (lea eax, [ecx+ecx*2] / mov dword [esp+0x34], 0): edx the
/// rows, ecx the row, [esp+0x8c] the number of rows. No flag is read before 0x83fa4d's cmp.
const SHORTLIST: Head = Head {
    at: 0x83fa25,
    original: &[0x8d, 0x04, 0x49, 0xc7, 0x44, 0x24, 0x34, 0x00, 0x00, 0x00, 0x00],
    pushes: &[0x8b, 0x84, 0x24, 0xac, 0x00, 0x00, 0x00, 0x50, 0x51, 0x52], // mov eax, [esp+0xac]; push eax; push ecx; push edx
    args: 3,
};
/// The club loop head 0x842d97 (mov eax, [ebp] / mov ecx, [0xae23b4]): ebp the club id being
/// looked at, [esp+0x10] its index; the add at 0x842da0 sets the flags again.
const CLUB_LOOP: Head = Head {
    at: 0x842d97,
    original: &[0x8b, 0x45, 0x00, 0x8b, 0x0d, 0xb4, 0x23, 0xae, 0x00],
    pushes: &[0x8b, 0x44, 0x24, 0x30, 0x50, 0x55], // mov eax, [esp+0x30]; push eax; push ebp
    args: 2,
};

unsafe fn fetch(at: usize) {
    use std::arch::x86::{_mm_prefetch, _MM_HINT_T0};
    _mm_prefetch::<_MM_HINT_T0>(at as *const i8);
}

/// At the candidate loop head: `rows` of 12 bytes, the staff id first; `row`; `n` rows. The link
/// and record of the row 8 on, the record and contract of the row 4 on.
unsafe extern "C" fn shortlist_prefetch(rows: usize, row: usize, n: usize) {
    let (staff, links) = (*(STAFF as *const usize), *(LINKS as *const usize));
    if row + FAR < n {
        let id = *((rows + (row + FAR) * 12) as *const u32) as usize;
        fetch(links.wrapping_add(id.wrapping_mul(0x4f)));
        fetch(staff.wrapping_add(id.wrapping_mul(0x6e)));
    }
    if row + NEAR < n {
        let id = *((rows + (row + NEAR) * 12) as *const u32) as usize;
        let rec = staff.wrapping_add(id.wrapping_mul(0x6e));
        fetch(rec);
        fetch(rec + 0x40);
        fetch(rec + 0x6d);
        let table = *(CONTRACTS as *const usize);
        if id < *(STAFF_COUNT as *const usize) && table != 0 {
            let link = *((links + id * 0x4f) as *const i32);
            if link >= 0 {
                let c = (*(table as *const usize)).wrapping_add(link as usize * 0x50);
                fetch(c);
                fetch(c + 0x4f);
            }
        }
    }
}

/// At the club loop head: `at` the club id being looked at in the list, `i` its index. The club
/// record of the club 8 on (up to +0xd2, the manager pointer at +0xcf), the manager of the club
/// 4 on (0x842e10 reads it through 0x600a50).
unsafe extern "C" fn club_prefetch(at: usize, i: usize) {
    let n = (*(CLUB_COUNT as *const i32)).max(0) as usize;
    let clubs = *(CLUBS as *const usize);
    if i + FAR < n {
        let id = *((at + FAR * 4) as *const u32) as usize;
        let rec = clubs.wrapping_add(id.wrapping_mul(0x245));
        for o in [0, 0x40, 0x80, 0xc0, 0xd2] {
            fetch(rec.wrapping_add(o));
        }
    }
    if i + NEAR < n {
        let id = *((at + NEAR * 4) as *const u32) as usize;
        let manager = ((clubs + id * 0x245 + 0xcf) as *const usize).read_unaligned();
        if manager != 0 {
            fetch(manager);
            fetch(manager.wrapping_add(0x40));
        }
    }
}

/// The stub a loop head jumps to: the call with every register kept, then the moved instructions
/// and back after them.
fn stub_code(head: &Head, stub: usize, func: usize) -> Vec<u8> {
    let rel = |code: &Vec<u8>, to: usize| (to as i32).wrapping_sub((stub + code.len() + 4) as i32).to_le_bytes();
    let mut code = vec![0x60];
    code.extend_from_slice(head.pushes);
    code.push(0xe8);
    let r = rel(&code, func);
    code.extend_from_slice(&r);
    code.extend_from_slice(&[0x83, 0xc4, head.args * 4, 0x61]);
    code.extend_from_slice(head.original);
    code.push(0xe9);
    let r = rel(&code, head.at + head.original.len());
    code.extend_from_slice(&r);
    code
}

/// Writes `bytes` over the game's code at `at`.
unsafe fn write(at: usize, bytes: &[u8]) {
    let mut old = 0;
    crate::VirtualProtect(at as *mut u8, bytes.len(), 0x40, &mut old);
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    crate::VirtualProtect(at as *mut u8, bytes.len(), old, &mut old);
}

/// A jump at `at` to `to`, nops to `len`.
fn jump(at: usize, to: usize, len: usize) -> Vec<u8> {
    let mut j = vec![0x90u8; len];
    j[0] = 0xe9;
    j[1..5].copy_from_slice(&(to as i32).wrapping_sub((at + 5) as i32).to_le_bytes());
    j
}

unsafe fn hook(head: &Head, func: usize) {
    if std::slice::from_raw_parts(head.at as *const u8, head.original.len()) != head.original {
        crate::log(&format!("faster days: {:#x} is not the original code, left alone", head.at));
        return;
    }
    let stub = crate::VirtualAlloc(0, 64, 0x3000, 0x40) as usize;
    if stub == 0 {
        return;
    }
    let code = stub_code(head, stub, func);
    std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
    write(head.at, &jump(head.at, stub, head.original.len()));
}

// ---- Date::days_since ----

const DAYS_SINCE: usize = 0x54cdb0;
const DAYS_SINCE_START: [u8; 8] = [0x83, 0xec, 0x0c, 0xa0, 0x18, 0x24, 0xae, 0x00]; // sub esp, 0xc; mov al, [0xae2418]
const STATIC_DATE: usize = 0xae2470; // day i16, year u16, a dword; set at the first call
const STATIC_SET: usize = 0xae2418; // bit 0: the static date is set

fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

/// Leap years in 0..=n (year 0 is one), 0 for n < 0.
fn leaps_to(n: i32) -> i32 {
    if n < 0 { 0 } else { n / 4 - n / 100 + n / 400 + 1 }
}

/// The days the original's year loops add: a later `arg` year (0x54ce4f) subtracts the days of
/// the years (y - 1) & 0xffff for y from this year up to the arg's (year 0 counts 65535 first);
/// an earlier one (0x54ced9) adds those of the arg's year up to this year - 1.
fn years_between(this_year: u16, arg_year: u16) -> i32 {
    let (ty, ay) = (this_year as i32, arg_year as i32);
    if ay > ty {
        let lo = if ty == 0 { 0 } else { ty - 1 };
        let hi = ay - 2;
        let leaps = if hi >= lo { leaps_to(hi) - leaps_to(lo - 1) } else { 0 };
        -(365 * (ay - ty) + leaps)
    } else if ay < ty {
        365 * (ty - ay) + leaps_to(ty - 1) - leaps_to(ay - 1)
    } else {
        0
    }
}

/// thiscall(this, a Date by value) -> this - arg in days, as 0x54cdb0: the static date becomes
/// this with the arg's year when the years differ (0x417c10 and 0x54cf3a), as it was otherwise.
unsafe extern "thiscall" fn days_since(this: *const u8, arg: u32, _arg_rest: u32) -> i32 {
    if *(STATIC_SET as *const u8) & 1 == 0 {
        // (the first call's set-up, 0x54cdc6; its atexit entry 0x54cf60 only returns)
        *(STATIC_SET as *mut u8) |= 1;
        *(STATIC_DATE as *mut u16) = 0x28;
        *((STATIC_DATE + 2) as *mut u16) = 0x7b4;
        *((STATIC_DATE + 4) as *mut u32) = 1;
    }
    let (this_day, this_year) = ((this as *const i16).read_unaligned(), (this.add(2) as *const u16).read_unaligned());
    let (arg_day, arg_year) = (arg as u16 as i16, (arg >> 16) as u16);
    if this_year != arg_year {
        std::ptr::copy_nonoverlapping(this, STATIC_DATE as *mut u8, 8);
        *((STATIC_DATE + 2) as *mut u16) = arg_year;
    }
    years_between(this_year, arg_year).wrapping_add(this_day as i32 - arg_day as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's loops, step by step (0x54ce4f..0x54cead, 0x54ced9..0x54cf34).
    fn slow(this_year: u16, arg_year: u16) -> i32 {
        let days = |y: u16| if leap(y as i32) { 366 } else { 365 };
        let mut edi = 0i32;
        let mut si = this_year;
        if arg_year > this_year {
            while si < arg_year {
                edi -= days(si.wrapping_sub(1));
                si += 1;
            }
        } else if arg_year < this_year {
            while si > arg_year {
                si -= 1;
                edi += days(si);
            }
        }
        edi
    }

    #[test]
    fn years_counted_at_once_as_one_by_one() {
        let mut pairs = vec![(0u16, 2002u16), (2002, 0), (0, 0), (0, 1), (1, 0), (0, 2), (1999, 2000), (2000, 2001), (2100, 1899), (65535, 0), (0, 65535), (1600, 2400)];
        let mut x = 12345u32;
        for _ in 0..20_000 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let a = (x >> 8) as u16 % 3000;
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let b = (x >> 8) as u16 % 3000;
            pairs.push((a, b));
        }
        for (a, b) in pairs {
            assert_eq!(years_between(a, b), slow(a, b), "{a} {b}");
        }
    }

    #[test]
    fn stubs_return_after_the_moved_code() {
        let (stub, func) = (0x1000_0000usize, 0x1200_0000usize);
        for head in [&SHORTLIST, &CLUB_LOOP] {
            let code = stub_code(head, stub, func);
            let call = 1 + head.pushes.len();
            assert_eq!(code[call], 0xe8);
            let call_end = stub + call + 5;
            assert_eq!(i32::from_le_bytes(code[call + 1..call + 5].try_into().unwrap()) as usize, func.wrapping_sub(call_end));
            let back = i32::from_le_bytes(code[code.len() - 4..].try_into().unwrap());
            assert_eq!(((stub + code.len()) as i32).wrapping_add(back) as usize, head.at + head.original.len());
            assert!(code.windows(head.original.len()).any(|w| w == head.original));
        }
        assert_eq!(jump(0x54cdb0, 0x54cdb0 + 5 + 16, 8), [0xe9, 16, 0, 0, 0, 0x90, 0x90, 0x90]);
    }
}

/// Once, as the DLL loads: each place only where it is the original's code.
pub(crate) unsafe fn install() {
    hook(&SHORTLIST, shortlist_prefetch as usize);
    hook(&CLUB_LOOP, club_prefetch as usize);
    if std::slice::from_raw_parts(DAYS_SINCE as *const u8, 8) == DAYS_SINCE_START {
        write(DAYS_SINCE, &jump(DAYS_SINCE, days_since as usize, 8));
    } else {
        crate::log("faster days: 0x54cdb0 is not the original code, left alone");
    }
    crate::log("faster days: shortlist and club loops prefetched, Date::days_since counted at once");
}
