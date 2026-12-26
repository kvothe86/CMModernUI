//! The fine colours of the frame. The game draws in 16 bits (5-6-5): 32 steps of red and blue, so whatever is mixed (dark
//! glass over a picture, the edges of letters, a stretched picture) came out in bands and speckles. Beside each pixel of
//! the frame stands its colour in 8 bits a channel; the game still sees its own 16 bits. A fine colour counts only while it
//! rounds to the pixel that is there: what the game draws over it by itself is shown as before.
//!
//! All calls come from the thread that draws. The memory is Windows' own, outside the game's heaps, whose addresses the
//! simulation keeps equal from run to run.

use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

use crate::win;

static FRAME: AtomicUsize = AtomicUsize::new(0); // the 16-bit pixels of the frame
static FINE: AtomicUsize = AtomicUsize::new(0); // as many u32, 0x00RRGGBB
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The fine colours of the images the game keeps (the background, what is under an open menu): image, memory, count.
static KEPT: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());

pub fn to_16(c: u32) -> u16 {
    ((c >> 8 & 0xf800) | (c >> 5 & 0x7e0) | (c >> 3 & 0x1f)) as u16
}

pub fn from_16(p: u16) -> u32 {
    crate::apresentacao::rgb565_para_32(p)
}

/// The colour to show: the fine one when it belongs to the pixel.
pub fn shown(p: u16, fine: u32) -> u32 {
    if to_16(fine) == p { fine } else { from_16(p) }
}

/// A new frame of `pixels`.
pub unsafe fn frame(pixels: &[u16]) {
    release(FINE.swap(0, Relaxed));
    let memory = reserve(pixels.len());
    COUNT.store(if memory != 0 { pixels.len() } else { 0 }, Relaxed);
    FRAME.store(pixels.as_ptr() as usize, Relaxed);
    FINE.store(memory, Relaxed);
}

/// The fine colours of `count` pixels of the frame from address `at` (empty when they are not all in the frame).
unsafe fn span<'a>(at: usize, count: usize) -> &'a mut [u32] {
    let first = at.wrapping_sub(FRAME.load(Relaxed)) / 2;
    if first.checked_add(count).is_none_or(|end| end > COUNT.load(Relaxed)) {
        return &mut [];
    }
    core::slice::from_raw_parts_mut((FINE.load(Relaxed) as *mut u32).add(first), count)
}

/// The same for the pixels of a frame, to show them; empty when it is another surface.
pub unsafe fn of(pixels: &[u16]) -> &[u32] {
    span(pixels.as_ptr() as usize, pixels.len())
}

/// Reads the pixel at address `at`.
pub unsafe fn read(at: usize) -> [u8; 3] {
    let p = core::ptr::read_unaligned(at as *const u16);
    let [_, r, g, b] = span(at, 1).first().map_or(from_16(p), |&f| shown(p, f)).to_be_bytes();
    [r, g, b]
}

/// Writes the pixel at address `at`.
pub unsafe fn write(at: usize, [r, g, b]: [u8; 3]) {
    let c = u32::from_be_bytes([0, r, g, b]);
    core::ptr::write_unaligned(at as *mut u16, to_16(c));
    if let Some(f) = span(at, 1).first_mut() {
        *f = c;
    }
}

/// The frame's pixels from `at` were filled with one colour.
pub unsafe fn filled(at: usize, count: usize, p: u16) {
    span(at, count).fill(from_16(p));
}

/// Room for the fine colours of an image of the game; what it had before is gone. Empty without memory.
pub unsafe fn image<'a>(image: usize, count: usize) -> &'a mut [u32] {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, memory, _)) = kept.iter().find(|k| k.0 == image && k.2 == count) {
        return core::slice::from_raw_parts_mut(memory as *mut u32, count);
    }
    drop_image(&mut kept, image);
    let memory = reserve(count);
    if memory == 0 {
        return &mut [];
    }
    kept.push((image, memory, count));
    core::slice::from_raw_parts_mut(memory as *mut u32, count)
}

pub unsafe fn forget(image: usize) {
    crate::hd::forget(image);
    drop_image(&mut KEPT.lock().unwrap_or_else(|e| e.into_inner()), image);
}

unsafe fn drop_image(kept: &mut Vec<(usize, usize, usize)>, image: usize) {
    if let Some(k) = kept.iter().position(|k| k.0 == image) {
        release(kept.swap_remove(k).1);
    }
}

/// A row of the frame goes into an image (`row` of its rows).
pub unsafe fn save_row(to: &mut [u32], row: usize, at: usize, wide: usize) {
    if let Some(to) = to.get_mut(row * wide..(row + 1) * wide) {
        let from = span(at, wide);
        if from.len() == wide { to.copy_from_slice(from) } else { to.fill(0) }
    }
}

/// And a row of an image back into the frame, after its 16-bit pixels; an image without fine colours gives those.
pub unsafe fn restore_row(image: usize, count: usize, row: usize, at: usize, wide: usize) {
    let to = span(at, wide);
    if to.is_empty() {
        return;
    }
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    match kept.iter().find(|k| k.0 == image && k.2 == count && (row + 1) * wide <= count) {
        Some(k) => core::ptr::copy_nonoverlapping((k.1 as *const u32).add(row * wide), to.as_mut_ptr(), wide),
        None => {
            for (k, f) in to.iter_mut().enumerate() {
                *f = from_16(core::ptr::read_unaligned((at + 2 * k) as *const u16));
            }
        }
    }
}

pub(crate) unsafe fn reserve(count: usize) -> usize {
    win::VirtualAlloc(core::ptr::null_mut(), (count * 4).max(4), win::MEM_COMMIT | win::MEM_RESERVE, win::PAGE_READWRITE) as usize
}

pub(crate) unsafe fn release(memory: usize) {
    if memory != 0 {
        win::VirtualFree(memory as *mut _, 0, 0x8000); // MEM_RELEASE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fine_colours_follow_the_pixels() {
        let _one = crate::hd::ONE_FRAME.lock().unwrap_or_else(|e| e.into_inner());
        for p in 0..=0xffffu16 {
            assert_eq!(to_16(from_16(p)), p);
        }
        let mut px = vec![0u16; 8 * 4];
        let base = px.as_ptr() as usize;
        unsafe {
            frame(&px);
            write(base + 18, [101, 102, 103]);
            assert_eq!((read(base + 18), px[9]), ([101, 102, 103], to_16(0x656667)));
            save_row(image(7, 8), 0, base + 16, 8);
            filled(base + 16, 8, 0);
            restore_row(7, 8, 0, base + 16, 8);
            assert_eq!(read(base + 18), [101, 102, 103], "kept under a menu");
            px[9] = 0xffff; // the game draws over it by itself
            assert_eq!(read(base + 18), [255; 3]);
            let other = [5u16; 4];
            assert!(of(&other).is_empty() && read(other.as_ptr() as usize) == [0, 0, 41]);
            forget(7);
        }
    }
}
