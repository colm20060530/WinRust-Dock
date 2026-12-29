//! A static white tint in the existing layered bitmap. No backdrop capture or extra frame clock.
use super::*;
use std::cell::RefCell;

pub(super) const TINT: u8 = 27;
thread_local! {
    static TILES: RefCell<Vec<(RECT, u32, i32)>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn tile(r: RECT, a: u32, radius: i32) {
    if a != 0 { TILES.with_borrow_mut(|v| v.push((r, a.min(255), radius))); }
}

fn coverage(x: i32, y: i32, w: i32, h: i32, rad: i32) -> u32 {
    let r = rad.min(w / 2).min(h / 2);
    let dx = r - 1 - x.min(w - 1 - x);
    let dy = r - 1 - y.min(h - 1 - y);
    if dx < 0 || dy < 0 { return 255; }
    let dist = ((dx as f32 + 0.5).powi(2) + (dy as f32 + 0.5).powi(2)).sqrt();
    ((r as f32 + 0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u32
}

// A second layer of white behind the icon. Opaque icon and glyph pixels stay identical.
fn lift(p: u32, a: u32) -> u32 {
    p + ((a * (255 - (p >> 24)) + 127) / 255) * 0x01010101
}

pub(super) fn finish(px: &mut [u32], w: i32, h: i32) {
    TILES.with_borrow_mut(|v| {
        let valid = w > 0 && h > 0 && px.len() == w as usize * h as usize;
        if !valid { v.clear(); return; }
        for (r, a, rad) in v.drain(..) {
            for y in r.top.max(0)..r.bottom.min(h) {
                for x in r.left.max(0)..r.right.min(w) {
                    let c = coverage(x-r.left, y-r.top, r.right-r.left, r.bottom-r.top, rad);
                    let p = &mut px[(y*w+x) as usize];
                    *p = lift(*p, (a*c+127)/255);
                }
            }
        }
        // Only visit the four corners of the background.
        let rad = sc(14).min(h/2).min(w/2);
        for y in 0..rad {
            for x in 0..rad {
                let c = coverage(x, y, w, h, rad);
                if c == 255 { continue; }
                for i in [y*w+x, y*w+w-1-x, (h-1-y)*w+x, (h-y)*w-1-x] {
                    let p = &mut px[i as usize];
                    let ch = |s: u32| ((((*p >> s) & 255)*c+127)/255) << s;
                    *p = ch(24) | ch(16) | ch(8) | ch(0);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bubble_geometry() {
        assert_eq!(coverage(0,0,650,56,18), 0);
        assert_eq!(coverage(30,0,650,56,18), 255);
        for x in 0..18 {
            assert_eq!(coverage(x,4,650,56,18), coverage(649-x,51,650,56,18));
        }
    }
    #[test]
    fn bubble_contrast() {
        assert_eq!(lift(0xff123456, 47), 0xff123456);
        assert_eq!(lift(0, TINT.into()), 0x1b1b1b1b);
        assert_eq!(lift(0x1b1b1b1b,43), 0x41414141);
    }
}
