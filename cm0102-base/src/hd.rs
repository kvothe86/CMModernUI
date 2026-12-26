//! The sharp picture: the frame drawn a second time, at the size it has on the monitor.
//!
//! The game draws 1920x1080 pixels. In a larger window that picture was stretched (2433x1369 on an ultrawide screen:
//! each pixel became 1.27), which leaves letters, lines and crests soft and uneven however it is done. So the drawing
//! routines draw everything twice: into the frame, which the game, its layout, the mouse and the network keep using, and
//! here, with the letters, corners and pictures made at the real size. The window gets this one, pixel for pixel.
//!
//! Beside it stands what the frame held when the sharp picture was last right (`seen`). What some routine drew into the
//! frame only differs from that, and is stretched into its place here (`sync`): nothing can be missing, at worst it is
//! as soft as before.
//!
//! All calls come from the thread that draws. The memory is Windows' own, as in `fina`.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::fina;

/// left, top, right, bottom of the frame, the last two in it.
type Rect = [i32; 4];

struct State {
    /// The frame and its size; the sharp picture and its size (`picture` 0: off).
    frame: usize,
    w: i32,
    h: i32,
    picture: usize,
    dw: i32,
    dh: i32,
    seen: usize,
    /// For each column and row of the picture: the frame's one it shows and the part (of 256) of the next.
    columns: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
    kept: Vec<Kept>,
    /// Thin lines stand at the far end of their pixel (the right and bottom edges of a box), or fill it.
    far_end: bool,
    whole: bool,
}

/// The sharp pixels of an image of the game (`fina::image`): where in the frame it was taken, and the picture's size then.
struct Kept {
    image: usize,
    rect: Rect,
    size: (i32, i32),
    memory: usize,
    /// Of what the frame held there (`sum`): an image can get other pixels.
    sum: u32,
}

struct Racy(UnsafeCell<State>);
unsafe impl Sync for Racy {} // (one thread draws)

static STATE: Racy = Racy(UnsafeCell::new(State {
    frame: 0, w: 0, h: 0, picture: 0, dw: 0, dh: 0, seen: 0, columns: Vec::new(), rows: Vec::new(), kept: Vec::new(), far_end: false, whole: false,
}));
/// How many pixels of what is being drawn stand on one of the frame (1 while the frame itself is drawn).
static UNIT: AtomicU32 = AtomicU32::new(0x3f80_0000);

#[allow(clippy::mut_from_ref)]
unsafe fn state() -> &'static mut State {
    &mut *STATE.0.get()
}

/// Whether there is a sharp picture.
pub fn on() -> bool {
    unsafe { state().picture != 0 }
}

/// The sharp picture's pixels and size.
pub fn picture() -> Option<(*const u32, i32, i32)> {
    let s = unsafe { state() };
    (s.picture != 0).then_some((s.picture as *const u32, s.dw, s.dh))
}

/// A new frame of w x h pixels: no sharp picture until `resize`.
pub unsafe fn frame(pixels: &[u16], w: i32, h: i32) {
    off();
    let s = state();
    (s.frame, s.w, s.h) = (pixels.as_ptr() as usize, w, h);
}

/// Whether these pixels are the frame.
pub fn is_frame(pixels: usize) -> bool {
    unsafe { state().frame == pixels }
}

/// The frame's size.
pub fn frame_size() -> (i32, i32) {
    let s = unsafe { state() };
    (s.w, s.h)
}

unsafe fn off() {
    let s = state();
    fina::release(core::mem::take(&mut s.picture));
    fina::release(core::mem::take(&mut s.seen));
    for k in s.kept.drain(..) {
        fina::release(k.memory);
    }
    (s.dw, s.dh) = (0, 0);
}

/// Makes the sharp picture `size` large (None: none); true when that is a change. It then holds the frame, stretched.
pub unsafe fn resize(size: Option<(i32, i32)>) -> bool {
    let s = state();
    let size = if s.frame == 0 { (0, 0) } else { size.unwrap_or((0, 0)) };
    if size == (s.dw, s.dh) {
        return false;
    }
    off();
    if size == (0, 0) {
        return true;
    }
    s.picture = fina::reserve((size.0 * size.1) as usize);
    s.seen = fina::reserve((s.w * s.h) as usize / 2 + 1);
    (s.dw, s.dh) = size; // (without memory too: not asked again and again)
    if s.picture == 0 || s.seen == 0 {
        fina::release(core::mem::take(&mut s.picture));
        fina::release(core::mem::take(&mut s.seen));
        return true;
    }
    let along = |n: i32, of: i32| {
        (0..n).map(|k| {
            let at = (((k as f64 + 0.5) * of as f64 / n as f64 - 0.5).clamp(0.0, (of - 1) as f64) * 256.0) as u32;
            (at >> 8, at & 0xff)
        }).collect()
    };
    (s.columns, s.rows) = (along(s.dw, s.w), along(s.dh, s.h));
    stale();
    sync([0, 0, s.w - 1, s.h - 1]);
    true
}

/// Everything here is out of date.
unsafe fn stale() {
    let s = state();
    let n = (s.w * s.h) as usize;
    let (frame, seen) = (core::slice::from_raw_parts(s.frame as *const u16, n), core::slice::from_raw_parts_mut(s.seen as *mut u16, n));
    for (seen, p) in seen.iter_mut().zip(frame) {
        *seen = !p;
    }
}

/// Where the frame's column or row `v` starts in the sharp picture.
fn place(v: i32, n: i32, of: i32) -> i32 {
    (2 * v * n + of) / (2 * of)
}

pub fn x(v: i32) -> i32 {
    let s = unsafe { state() };
    place(v, s.dw, s.w)
}

pub fn y(v: i32) -> i32 {
    let s = unsafe { state() };
    place(v, s.dh, s.h)
}

/// How many times larger the sharp picture is (1 without).
pub fn scale() -> f32 {
    let s = unsafe { state() };
    if s.picture == 0 { 1.0 } else { s.dw as f32 / s.w as f32 }
}

/// A length of the frame in whole pixels of the sharp picture.
pub fn size(v: i32) -> i32 {
    ((v as f32 * scale()).round() as i32).max(1)
}

/// In a shade of `paint`: the thickness of a thin line, in pixels of the frame.
#[inline(always)]
pub fn thin() -> f32 {
    let unit = f32::from_bits(UNIT.load(Relaxed));
    unit.round().max(1.0) / unit
}

/// In a shade of `paint`: how far its points stand apart, in pixels of the frame.
#[inline(always)]
pub fn step() -> f32 {
    1.0 / f32::from_bits(UNIT.load(Relaxed))
}

/// In a shade of `paint`: a share that falls from 1 to 0 over one pixel of the frame, made as steep as the picture allows.
#[inline(always)]
pub fn rim(share: f32) -> f32 {
    (share - 0.5) * f32::from_bits(UNIT.load(Relaxed)) + 0.5
}

/// The pixels from `from` up to `to` (not in it) of the frame in the sharp picture. A line of one or two pixels is
/// equally thick wherever it stands.
fn span(from: i32, to: i32, n: i32, of: i32, far_end: bool, whole: bool) -> (i32, i32) {
    let (a, b) = (place(from, n, of), place(to, n, of));
    if to - from > 2 || whole {
        return (a, b);
    }
    let thick = (((to - from) as f32 * n as f32 / of as f32).round() as i32).max(1);
    if far_end { (b - thick, b) } else { (a, (a + thick).min(n)) }
}

/// Draws the lines in `draw` at the far end of their pixels: the right and bottom edges of a box.
pub fn at_far_end(far: bool, draw: impl FnOnce()) {
    let before = unsafe { core::mem::replace(&mut state().far_end, far) };
    draw();
    unsafe { state().far_end = before };
}

/// Draws the lines in `draw` as thick as they must be to leave no gap: lines beside one another that make a face.
pub fn without_gaps(draw: impl FnOnce()) {
    let before = unsafe { core::mem::replace(&mut state().whole, true) };
    draw();
    unsafe { state().whole = before };
}

/// Draws in `rect` of the frame with `frame`, and the same in the sharp picture with `sharp`.
#[inline]
pub unsafe fn both(rect: Rect, frame: impl FnOnce(), sharp: impl FnOnce()) {
    if !on() {
        return frame();
    }
    sync(rect);
    frame();
    sharp();
    commit(rect);
}

fn inside(s: &State, [x1, y1, x2, y2]: Rect) -> Rect {
    [x1.max(0), y1.max(0), x2.min(s.w - 1), y2.min(s.h - 1)]
}

/// The sharp picture is right in `rect` as it is now.
unsafe fn commit(rect: Rect) {
    let s = state();
    let [x1, y1, x2, y2] = inside(s, rect);
    if x2 < x1 {
        return;
    }
    for row in y1..=y2 {
        let at = 2 * (row * s.w + x1) as usize;
        core::ptr::copy_nonoverlapping((s.frame + at) as *const u16, (s.seen + at) as *mut u16, (x2 - x1 + 1) as usize);
    }
}

/// Runs `work` for each of `rows`, on four cores when there is much to do.
fn spread(rows: core::ops::Range<i32>, much: bool, work: impl Fn(core::ops::Range<i32>) + Sync) {
    if !much {
        return work(rows);
    }
    let part = (rows.len() as i32 + 3) / 4;
    std::thread::scope(|t| {
        for k in 1..4 {
            let (work, from, to) = (&work, (rows.start + k * part).min(rows.end), (rows.start + (k + 1) * part).min(rows.end));
            t.spawn(move || work(from..to));
        }
        work(rows.start..(rows.start + part).min(rows.end));
    });
}

/// What was drawn into `rect` of the frame only comes into the sharp picture, stretched.
pub unsafe fn sync(rect: Rect) {
    if !on() {
        return;
    }
    let s = &*state();
    let [x1, y1, x2, y2] = inside(s, rect);
    if x2 < x1 || y2 < y1 {
        return;
    }
    let wide = (x2 - x1 + 1) as usize;
    let line = |of: usize, row: i32| core::slice::from_raw_parts((of + 2 * (row * s.w + x1) as usize) as *const u16, wide);
    let work = |rows: core::ops::Range<i32>| {
        for row in rows {
            let (now, seen) = (line(s.frame, row), line(s.seen, row));
            if now == seen {
                continue;
            }
            let mut k = 0;
            while k < wide {
                if now[k] == seen[k] {
                    k += 1;
                    continue;
                }
                let from = k;
                while k < wide && now[k] != seen[k] {
                    k += 1;
                }
                stretch(s, x1 + from as i32, x1 + k as i32, row);
            }
        }
    };
    let much = wide as i32 * (y2 - y1 + 1) > 200_000 && line(s.frame, y1) != line(s.seen, y1);
    spread(y1..y2 + 1, much, work);
    commit(rect);
}

fn mix(a: u32, b: u32, t: u32) -> u32 {
    let part = |mask: u32| ((((a & mask) as u64 * (256 - t) as u64 + (b & mask) as u64 * t as u64) >> 8) as u32) & mask;
    part(0xff00ff) | part(0x00ff00)
}

/// The pixels x1 to x2 (not in it) of row `row` of the frame, stretched (bilinear).
unsafe fn stretch(s: &State, x1: i32, x2: i32, row: i32) {
    let (a, b) = (place(x1, s.dw, s.w) as usize, place(x2, s.dw, s.w) as usize);
    if a == b {
        return;
    }
    let first = s.columns[a].0;
    let last = (s.columns[b - 1].0 + 1).min(s.w as u32 - 1);
    let colour = |x: u32, y: u32| {
        let [r, g, b] = fina::read(s.frame + 2 * (y * s.w as u32 + x) as usize);
        u32::from_be_bytes([0, r, g, b])
    };
    let mut between = Vec::with_capacity((last - first + 1) as usize);
    for to in place(row, s.dh, s.h)..place(row + 1, s.dh, s.h) {
        let (y, ty) = s.rows[to as usize];
        let next = (y + 1).min(s.h as u32 - 1);
        between.clear();
        between.extend((first..=last).map(|x| if ty == 0 { colour(x, y) } else { mix(colour(x, y), colour(x, next), ty) }));
        let out = pixels(s, to, a as i32, b as i32);
        for (out, &(x, tx)) in out.iter_mut().zip(&s.columns[a..b]) {
            let k = (x - first) as usize;
            *out = mix(between[k], between[(k + 1).min(between.len() - 1)], tx);
        }
    }
}

/// The sharp picture's row `row` from column a to b (not in it).
unsafe fn pixels(s: &State, row: i32, a: i32, b: i32) -> &'static mut [u32] {
    core::slice::from_raw_parts_mut((s.picture as *mut u32).add((row * s.dw + a) as usize), (b - a).max(0) as usize)
}

/// Fills `rect` with a colour.
pub unsafe fn fill([x1, y1, x2, y2]: Rect, colour: u32) {
    let s = &*state();
    let ((a, b), (c, d)) = (span(x1, x2 + 1, s.dw, s.w, s.far_end, s.whole), span(y1, y2 + 1, s.dh, s.h, s.far_end, s.whole));
    for row in c..d {
        pixels(s, row, a, b).fill(colour);
    }
}

#[inline(always)]
fn blend(under: &mut u32, c: [i32; 3], share: f32) {
    if share >= 1.0 {
        *under = u32::from_be_bytes([0, c[0] as u8, c[1] as u8, c[2] as u8]);
    } else if share > 0.0 {
        let u = under.to_be_bytes();
        let part = |k: usize| (c[k] as f32 * share + u[k + 1] as f32 * (1.0 - share) + 0.5) as u8;
        *under = u32::from_be_bytes([0, part(0), part(1), part(2)]);
    }
}

/// Blends one row of `rect` of the frame over the sharp picture: a colour and its share for each of its pixels.
pub unsafe fn cells([x1, y1, x2, y2]: Rect, row: i32, shares: &[([i32; 3], f32)]) {
    let s = &*state();
    let ((a, b), (c, d)) = (span(x1, x2 + 1, s.dw, s.w, s.far_end, s.whole), span(y1, y2 + 1, s.dh, s.h, s.far_end, s.whole));
    // (where pixel k of `count` starts: in a thin line the parts of its thickness)
    let at = |k: i32, count: i32, from: i32, to: i32, first: i32, n: i32, of: i32| if count > 2 { place(first + k, n, of) } else { from + k * (to - from) / count };
    for to in at(row - y1, y2 - y1 + 1, c, d, y1, s.dh, s.h)..at(row - y1 + 1, y2 - y1 + 1, c, d, y1, s.dh, s.h) {
        let out = pixels(s, to, a, b);
        let mut left = 0;
        for (k, &(colour, share)) in shares.iter().enumerate() {
            let right = (at(k as i32 + 1, x2 - x1 + 1, a, b, x1, s.dw, s.w) - a) as usize;
            out[left..right].iter_mut().for_each(|under| blend(under, colour, share));
            left = right;
        }
    }
}

/// Blends a colour over each pixel of `rect`: `shade` gives it and its share for a point in the frame's coordinates (whole
/// numbers are the middles of the frame's pixels). `snapped`: the edges of `rect` are the edges of the shape.
pub unsafe fn paint([x1, y1, x2, y2]: Rect, snapped: bool, shade: impl Fn(f32, f32) -> ([i32; 3], f32) + Sync) {
    let s = &*state();
    let ((a, b), (c, d)) = (span(x1, x2 + 1, s.dw, s.w, s.far_end, s.whole), span(y1, y2 + 1, s.dh, s.h, s.far_end, s.whole));
    if b <= a || d <= c {
        return;
    }
    let map = |from: i32, to: i32, a: i32, b: i32, n: i32, of: i32| {
        if snapped {
            let step = (to - from + 1) as f32 / (b - a) as f32;
            (from as f32 - 0.5 + step / 2.0, step)
        } else {
            let step = of as f32 / n as f32;
            ((a as f32 + 0.5) * step - 0.5, step)
        }
    };
    let ((left, across), (top, down)) = (map(x1, x2, a, b, s.dw, s.w), map(y1, y2, c, d, s.dh, s.h));
    UNIT.store(scale().to_bits(), Relaxed);
    spread(c..d, (b - a) * (d - c) > 150_000, |rows| {
        for row in rows {
            let y = top + (row - c) as f32 * down;
            for (k, under) in pixels(s, row, a, b).iter_mut().enumerate() {
                let (colour, share) = shade(left + k as f32 * across, y);
                blend(under, colour, share);
            }
        }
    });
    UNIT.store(1f32.to_bits(), Relaxed);
}

/// Blends a picture of wide x high pixels of the sharp picture over it, its top left at (left, top) there; `shade` gives
/// the colour and its share at a column and row of it.
pub unsafe fn stamp(left: i32, top: i32, wide: i32, high: i32, shade: impl Fn(i32, i32) -> ([i32; 3], f32)) {
    let s = &*state();
    let (a, b) = (left.max(0), (left + wide).min(s.dw));
    for row in top.max(0)..(top + high).min(s.dh) {
        for (k, under) in pixels(s, row, a, b).iter_mut().enumerate() {
            let (colour, share) = shade(a + k as i32 - left, row - top);
            blend(under, colour, share);
        }
    }
}

/// Changes each pixel of `rect`.
pub unsafe fn change([x1, y1, x2, y2]: Rect, to: impl Fn(u32) -> u32 + Sync) {
    let s = &*state();
    let (a, b) = (x(x1), x(x2 + 1));
    spread(y(y1)..y(y2 + 1), (x2 - x1) * (y2 - y1) > 150_000, |rows| {
        for row in rows {
            pixels(s, row, a, b).iter_mut().for_each(|p| *p = to(*p));
        }
    });
}

/// Keeps the sharp pixels of an image the game took from `rect` of the frame.
pub unsafe fn save(image: usize, rect: Rect) {
    if !on() {
        return;
    }
    sync(rect);
    forget(image);
    let s = state();
    let (a, b, c, d) = (x(rect[0]), x(rect[2] + 1), y(rect[1]), y(rect[3] + 1));
    let wide = (b - a) as usize;
    let memory = fina::reserve(wide * (d - c) as usize);
    if memory == 0 {
        return;
    }
    for row in c..d {
        core::ptr::copy_nonoverlapping(pixels(s, row, a, b).as_ptr(), (memory as *mut u32).add((row - c) as usize * wide), wide);
    }
    s.kept.push(Kept { image, rect, size: (s.dw, s.dh), memory, sum: sum(rect) });
}

/// A number that tells what the frame holds in `rect` from anything else.
unsafe fn sum([x1, y1, x2, y2]: Rect) -> u32 {
    let s = &*state();
    let mut sum = [1u32; 4];
    for row in y1..=y2 {
        let line = core::slice::from_raw_parts((s.frame + 2 * (row * s.w + x1) as usize) as *const u16, (x2 - x1 + 1) as usize);
        for eight in line.chunks(8) {
            for (k, two) in eight.chunks(2).enumerate() {
                let v = two[0] as u32 | (two.get(1).copied().unwrap_or(0) as u32) << 16;
                sum[k] = (sum[k].rotate_left(5) ^ v).wrapping_mul(0x9e37_79b1);
            }
        }
    }
    sum.into_iter().fold(0, |a, v| a.rotate_left(7) ^ v)
}

/// The game put an image back in `rect` of the frame. One of the whole screen (a background) is stretched once and kept.
pub unsafe fn restore(image: usize, rect: Rect) {
    if !on() {
        return;
    }
    let s = state();
    let now = sum(rect);
    if let Some(k) = s.kept.iter().find(|k| k.image == image && k.rect == rect && k.size == (s.dw, s.dh) && k.sum == now) {
        let (a, b, c, d) = (x(rect[0]), x(rect[2] + 1), y(rect[1]), y(rect[3] + 1));
        let wide = (b - a) as usize;
        for row in c..d {
            core::ptr::copy_nonoverlapping((k.memory as *const u32).add((row - c) as usize * wide), pixels(s, row, a, b).as_mut_ptr(), wide);
        }
        commit(rect);
    } else if rect == [0, 0, s.w - 1, s.h - 1] {
        stale();
        save(image, rect);
    }
}

/// The image is gone, or gets other pixels.
pub unsafe fn forget(image: usize) {
    let s = state();
    if let Some(k) = s.kept.iter().position(|k| k.image == image) {
        fina::release(s.kept.swap_remove(k).memory);
    }
}

#[cfg(test)]
pub(crate) static ONE_FRAME: std::sync::Mutex<()> = std::sync::Mutex::new(()); // (the frame is one for all tests)

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sharp_picture_follows_the_frame() {
        let _one = ONE_FRAME.lock().unwrap_or_else(|e| e.into_inner());
        let (w, h) = (192, 108);
        let mut px = vec![0u16; (w * h) as usize];
        let base = px.as_mut_ptr() as usize;
        let at = |x: i32, y: i32| base + 2 * (y * w + x) as usize;
        let square = |a: i32, b: i32, c: [u8; 3]| (a..=b).for_each(|y| (a..=b).for_each(|x| unsafe { fina::write(at(x, y), c) }));
        let sharp = |x: i32, y: i32| unsafe { let (p, dw, _) = picture().unwrap(); *p.add((y * dw + x) as usize) };
        unsafe {
            fina::frame(&px);
            frame(&px, w, h);
            assert!(!on() && resize(Some((243, 137))) && !resize(Some((243, 137))));
            // boxes side by side leave no gap, wherever they stand
            assert!((0..w).all(|k| x(k + 1) - x(k) >= 1));
            assert_eq!((x(0), x(w), y(h)), (0, 243, 137));
            // thin lines are equally thick everywhere
            for k in 0..w - 1 {
                let (a, b) = span(k, k + 1, 243, w, false, false);
                assert_eq!((a, b - a), (x(k), 1));
                assert_eq!(span(k, k + 1, 243, w, true, false).1, x(k + 1));
            }
            // drawn into the frame alone: stretched
            fina::write(at(50, 50), [255; 3]);
            sync([0, 0, w - 1, h - 1]);
            assert!(sharp(x(50), y(50)) & 0xff > 80 && sharp(x(53), y(50)) == 0);
            // drawn in both, kept, painted over and put back
            both([10, 10, 20, 20], || square(10, 20, [200, 100, 50]), || fill([10, 10, 20, 20], 0xc86432));
            assert_eq!((sharp(x(10), y(10)), sharp(x(21) - 1, y(21) - 1)), (0xc86432, 0xc86432));
            save(7, [5, 5, 30, 30]);
            both([5, 5, 30, 30], || square(5, 30, [0; 3]), || paint([5, 5, 30, 30], true, |_, _| ([9, 9, 9], 1.0)));
            assert_eq!(sharp(x(12), y(12)), 0x090909);
            square(10, 20, [200, 100, 50]);
            restore(7, [5, 5, 30, 30]);
            assert_eq!(sharp(x(12), y(12)), 0xc86432);
            // the thin edge of a box: one pixel at each side
            both([40, 40, 80, 80], || square(40, 80, [0; 3]), || {
                paint([40, 40, 80, 80], true, |x, _| (if x < 39.5 + thin() || x > 80.5 - thin() { [255; 3] } else { [0; 3] }, 1.0))
            });
            let lit: Vec<i32> = (x(40)..x(81)).filter(|&k| sharp(k, y(60)) != 0).collect();
            assert_eq!(lit, [x(40), x(81) - 1]);
            assert!(resize(None) && !on());
            frame(&[], 0, 0);
            fina::frame(&[]);
        }
    }

    #[test]
    fn colours_mix_by_channel() {
        assert_eq!((mix(0xff0080, 0x00ff80, 0), mix(0xff0080, 0xff0080, 100)), (0xff0080, 0xff0080));
        assert_eq!(mix(0x000000, 0xfefefe, 128), 0x7f7f7f);
    }
}
