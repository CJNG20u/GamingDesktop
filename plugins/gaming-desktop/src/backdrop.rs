//! The picture behind everything when no game brings one, and the frosted copy the glass panels show.
//! The copy is tiny and blurred once, on the loader's thread: drawn large it looks like blurred glass and costs no more than any
//! other picture.
use crate::{art::Key, gfx::Pixels};

/// Ends the name of the picture behind everything; the loader makes its frosted copy with it.
pub const SCENE: &str = "#scene";
/// Ends the name of a frosted copy.
pub const GLASS: &str = "#glass";
pub const GLASS_WIDTH: u32 = 160;

/// The frosted copy that belongs to a picture.
pub fn glass_of(k: &Key) -> Key { Key { id: k.id.replace(SCENE, GLASS), w: GLASS_WIDTH, h: (GLASS_WIDTH * k.h / k.w.max(1)).max(1) } }

/// Three passes of a box are close to a real blur.
pub fn frost(mut p: Pixels) -> Pixels {
    for _ in 0..3 { p.px = line(&p.px, p.w as usize, p.h as usize, true); p.px = line(&p.px, p.w as usize, p.h as usize, false) }
    p
}

fn line(px: &[u8], w: usize, h: usize, across: bool) -> Vec<u8> {
    const REACH: isize = 3;
    let mut out = vec![0u8; px.len()];
    let (len, count) = if across { (w, h) } else { (h, w) };
    let at = |n: usize, i: usize, c: usize| (if across { n * w + i } else { i * w + n }) * 4 + c;
    for n in 0..count { for c in 0..4 {
        let get = |i: isize| px[at(n, i.clamp(0, len as isize - 1) as usize, c)] as u32;
        let mut sum: u32 = (-REACH..=REACH).map(get).sum();
        for i in 0..len as isize {
            out[at(n, i as usize, c)] = (sum / (2 * REACH as u32 + 1)) as u8;
            sum = sum + get(i + REACH + 1) - get(i - REACH);
        }
    } }
    out
}

/// Evening hills in the colours of the theme: `low` is its darkest tone, `glow` lights the horizon.
pub fn hills(w: u32, h: u32, low: u32, glow: u32) -> Pixels {
    let ch = |c: u32, s: u32| (c >> s & 255) as f32;
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    let (low, glow) = ([ch(low, 0), ch(low, 8), ch(low, 16)], [ch(glow, 0), ch(glow, 8), ch(glow, 16)]);
    let top = mix(low, glow, 0.10);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let sun = ((u - 0.68).powi(2) * 2.2 + (v - 0.50).powi(2) * 5.0).sqrt();
        let mut c = mix(mix(top, glow, (v * 0.62).powi(2) * 0.9), glow, (0.5 - sun).max(0.0) * 0.85);
        for (i, (base, size, wave, shade)) in [(0.56, 0.07, 5.0, 0.20), (0.67, 0.09, 8.0, 0.12), (0.80, 0.08, 6.0, 0.05)].into_iter().enumerate() {
            let s = i as f32 * 1.7;
            let ridge = base - size * ((u * wave + s).sin() * 0.6 + (u * wave * 2.3 + s * 2.0).sin() * 0.28 + (u * wave * 5.1 + s).sin() * 0.12);
            // a soft edge: the picture is shown much larger than it is
            c = mix(c, mix(low, glow, shade), (v - ridge) * h as f32 * 0.7 + 0.5);
        }
        // breaks the steps between close dark tones
        let grain = ((x.wrapping_mul(1_973) ^ y.wrapping_mul(9_277)).wrapping_mul(26_699) >> 7 & 255) as f32 / 255.0 - 0.5;
        px.extend(c.map(|c| (c + grain).round().clamp(0.0, 255.0) as u8));
        px.push(255);
    } }
    Pixels { w, h, px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_smooths_and_keeps_size_and_light() {
        let px: Vec<u8> = (0..40 * 20u32).flat_map(|i| [if i / 40 < 10 { 0u8 } else { 200 }; 3].into_iter().chain([255])).collect();
        let p = frost(Pixels { w: 40, h: 20, px });
        let at = |x: usize, y: usize| p.px[(y * 40 + x) * 4] as i32;
        assert_eq!((p.w, p.h, p.px.len()), (40, 20, 3200));
        assert!(p.px.iter().skip(3).step_by(4).all(|a| *a == 255), "stays opaque");
        assert!(at(20, 9) > 20 && at(20, 10) < 180 && at(20, 0) < at(20, 9) && at(20, 19) > 150);
        assert_eq!(at(0, 9), at(39, 9), "the edges do not darken");
    }

    #[test]
    fn the_hills_are_a_whole_picture() {
        let p = hills(96, 54, 0x080b11, 0x3ee07a);
        assert_eq!(p.px.len(), 96 * 54 * 4);
        let light = |y: usize| p.px[y * 96 * 4..(y + 1) * 96 * 4].iter().map(|v| *v as u32).sum::<u32>();
        assert!(light(27) > light(52), "dark below, where the text and the panels are");
    }
}
