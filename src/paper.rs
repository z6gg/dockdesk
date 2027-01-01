// colors out of the wallpaper the way matugen and Android do it: Material You, with Google's own steps
use crate::anim::mix;
use crate::gfx::hex;
use material_colors::color::Argb;
use material_colors::hct::Hct;
use material_colors::quantize::{Quantizer, QuantizerCelebi};
use material_colors::scheme::variant::{SchemeMonochrome, SchemeTonalSpot};
use material_colors::score::Score;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

// the main color on something dark, on something light, and the one of them for the wallpaper itself
pub type Hues = [u32; 3];
static NOW: [AtomicU32; 3] = [const { AtomicU32::new(0x7f9fd0) }; 3];

pub fn hues(px: &[[u8; 3]], light: bool) -> Hues {
    let px: Vec<_> = px.iter().map(|p| Argb::new(255, p[0], p[1], p[2])).collect();
    let all = QuantizerCelebi::quantize(&px, 128).color_to_count;
    // nothing in it has a color: no blue made up for it, as Google does
    let none = Argb::new(0, 128, 128, 128);
    let top = Score::score(&all, Some(1), Some(none), None)[0];
    let src = Hct::new(Argb { alpha: 255, ..top });
    let of = |dark| {
        let c = if top.alpha == 0 { SchemeMonochrome::new(src, dark, None).scheme } else { SchemeTonalSpot::new(src, dark, None).scheme }.primary();
        (c.red as u32) << 16 | (c.green as u32) << 8 | c.blue as u32
    };
    let (a, b) = (of(true), of(false));
    [a, b, if light { b } else { a }]
}

// while a new wallpaper fades in, so do its colors
pub fn show(was: &Hues, new: &Hues, t: f32) {
    for i in 0..3 {
        let (a, b) = (hex(was[i], 1.0), hex(new[i], 1.0));
        let c = (0..3).fold(0, |c, j| c << 8 | (mix(a[j], b[j], t) * 255.0).round() as u32);
        NOW[i].store(c, Relaxed);
    }
}
pub fn get(i: usize) -> u32 {
    NOW[i].load(Relaxed)
}
