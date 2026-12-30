// SPDX-License-Identifier: GPL-3.0-only
//! Light lying on a surface: the haze of a plain rectangle, worked out
//! exactly rather than blurred.
//!
//! A rectangle seen through a soft blur is the product of two ramps, one
//! across and one down, so each pixel's share is two multiplications and no
//! second buffer. That is what lets a lamp's light on the shelf under it, or
//! a display's on the hood over it, spread as far as it does on the real
//! thing at no cost in memory.

use crate::surface::Soft;
use crate::surface::soft::Cell;
use crate::{Color, Rect, Surface};

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// How many cells a fade is handed to hardware in, which samples between
/// them: enough that none of them shows.
const CELLS: u32 = 32;

/// How much of the light reaches `at`, in half pixels, out of 256, along one
/// axis of a box from `lo` to `hi` softened by `spread`: half at each edge,
/// all of it `spread` inside and none `spread` outside.
fn reach(at: i32, lo: i32, hi: i32, spread: i32) -> i32 {
    let side = |into: i32| {
        // Position across the edge's fade, 0 to 256, then eased so the
        // fade has no corner at either end for the eye to find.
        let t = ((into + 2 * spread) * 64 / spread).clamp(0, 256);
        (t * t * (3 * 256 - 2 * t)) >> 16
    };
    // To the pixel's centre, so both edges fade alike.
    (side(at - 2 * lo) * side(2 * (hi - 1) - at)) >> 8
}

/// Blend the light of a rectangle `at`, softened over `spread` pixels
/// either side of its edge, at `strength` out of 255, clipped to `clip`.
/// Past 255, and up to 510, the faint part of the fade is lifted towards
/// the full light and the full light is left as it is.
///
/// The light is the colour `ink` and as strong as `color` is bright, which
/// are the same colour for a lamp's own haze and differ for light of one
/// colour thrown by a lamp that is lit in another.
pub(super) fn cast<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    spread: u32,
    color: Color,
    ink: Color,
    strength: u16,
) {
    let spread = spread.max(1) as i32;
    // On the surface as well as in the clip: a span that starts off its
    // left edge is not blended at all, and damage near an edge reaches past it.
    let Some(area) = at
        .inset(-spread)
        .intersection(clip)
        .and_then(|area| super::clip(surface, area))
    else {
        return;
    };
    // As strong as the colour is bright, as a haze is: a dark lamp throws
    // no light.
    let bright = i32::from(color.r.max(color.g).max(color.b));
    let strength = i32::from(strength.min(510));
    let most = i32::from(color.a) * strength.min(255) * bright / (255 * 255);
    let most = most * i32::from(ink.a) / 255;
    // What is added past full strength: none where the light is already
    // whole and none where there is none, so the fade gains no corner and
    // nothing is clipped at the top.
    let lift = (strength - 255).max(0);
    if most == 0 || at.is_empty() {
        return;
    }
    let alpha = |down: i32, across: i32| {
        let a = (most * down * across) >> 16;
        (a + a * (255 - a) * lift / (255 * 255)).clamp(0, 255) as u8
    };
    // From the outermost pixel lit, so a cell lies where it did whatever part
    // of the light is being repainted.
    let origin = (
        at.left().saturating_sub(spread),
        at.top().saturating_sub(spread),
    );
    let scale = (2 * spread as u32 / CELLS).max(1);
    // The centre of a cell, as the half pixels `reach` counts in.
    let centre = |origin: i32, cell: i32| 2 * origin + (2 * cell + 1) * scale as i32 - 1;
    let row = |y: i32, x: i32, out: &mut [Cell]| {
        let down = reach(centre(origin.1, y), at.top(), at.bottom(), spread);
        for (x, cell) in (x..).zip(out) {
            let across = reach(centre(origin.0, x), at.left(), at.right(), spread);
            let a = alpha(down, across);
            let part = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
            *cell = [part(ink.r), part(ink.g), part(ink.b), a];
        }
    };
    if surface.draw_soft(&Soft::new(origin, scale, area, &row)) {
        return;
    }
    let mut run = [Color::TRANSPARENT; RUN_LEN];
    let mut x = area.left();
    while x < area.right() {
        let count = ((area.right() - x) as usize).min(RUN_LEN);
        // The same for every row, and most of what a pixel costs.
        let mut across = [0; RUN_LEN];
        for (x, slot) in (x..).zip(&mut across[..count]) {
            *slot = reach(2 * x, at.left(), at.right(), spread);
        }
        for y in area.top()..area.bottom() {
            let down = reach(2 * y, at.top(), at.bottom(), spread);
            if down == 0 {
                continue;
            }
            for (slot, across) in run[..count].iter_mut().zip(across) {
                *slot = Color::rgba(ink.r, ink.g, ink.b, alpha(down, across));
            }
            surface.blend_span(x, y, &run[..count]);
        }
        x += count as i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemorySurface, PixelFormat, Size};

    fn lit(clip: Rect) -> MemorySurface {
        let mut s = MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888);
        let lamp = Rect::new(30, 20, 20, 20);
        cast(&mut s, lamp, clip, 10, Color::WHITE, Color::WHITE, 255);
        s
    }

    #[test]
    fn past_full_strength_the_fade_is_lifted_and_never_clipped() {
        let lit = |strength: u16| {
            let mut s = MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888);
            let lamp = Rect::new(30, 20, 20, 20);
            cast(&mut s, lamp, ALL, 10, Color::WHITE, Color::WHITE, strength);
            core::array::from_fn::<u8, 21, _>(|i| at(&s, 19 + i, 30))
        };
        let (full, more, most) = (lit(255), lit(382), lit(510));
        assert_eq!(lit(600), most, "held to twice full strength");
        for i in 0..21 {
            assert!(full[i] <= more[i] && more[i] <= most[i], "at {i}");
        }
        assert!(most[8] > full[8] + 30, "{most:?} against {full:?}");
        // Still rising all the way in: no run of pixels held at the top,
        // which a strength simply multiplied up would have.
        assert!(most.windows(2).all(|w| w[0] <= w[1]), "{most:?}");
        assert!(most[2..19].windows(2).all(|w| w[0] < w[1]), "{most:?}");
        assert!(most.windows(2).all(|w| w[1] - w[0] < 52), "{most:?}");
    }

    fn at(s: &MemorySurface, x: usize, y: usize) -> u8 {
        s.pixels()[y * s.stride() + x * 4]
    }

    const ALL: Rect = Rect::new(0, 0, 80, 60);

    #[test]
    fn the_light_falls_away_smoothly_and_is_gone_at_the_spread() {
        let s = lit(ALL);
        // Out to the middle: a box this narrow for its spread never quite
        // reaches full strength, the two edges' fades meeting there.
        let row: [u8; 11] = core::array::from_fn(|i| at(&s, 19 + i * 2, 30));
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
        // No step bigger than a fifth of the whole between neighbours.
        assert!(row.windows(2).all(|w| w[1] - w[0] < 52), "{row:?}");
        assert_eq!(at(&s, 19, 30), 0);
        assert!(at(&s, 39, 30) > 240);
    }

    #[test]
    fn both_sides_fade_alike() {
        let s = lit(ALL);
        for d in 0..12 {
            assert_eq!(at(&s, 30 - d, 30), at(&s, 49 + d, 30), "{d} out");
            assert_eq!(at(&s, 40, 20 - d.min(20)), at(&s, 40, 39 + d), "{d} up");
        }
    }

    #[test]
    fn damage_reaching_off_the_surface_lights_what_of_it_is_on() {
        let on = lit(ALL);
        let past = lit(Rect::new(-25, -9, 200, 200));
        assert!(on.pixels() == past.pixels());
    }

    #[test]
    fn light_cast_in_another_colour_is_as_strong_as_the_lamp_is_bright() {
        let shine = |lamp: Color| {
            let mut s = MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888);
            let lens = Rect::new(30, 20, 20, 20);
            cast(&mut s, lens, ALL, 10, lamp, Color::rgb(0, 0, 255), 255);
            // Blue is the first byte of a pixel, and the lamp is red.
            (at(&s, 40, 30), s.pixels()[30 * s.stride() + 40 * 4 + 2])
        };
        let (bright, red) = shine(Color::rgb(255, 0, 0));
        assert!(bright > 240 && red == 0, "the light is the ink's colour");
        let (dim, _) = shine(Color::rgb(60, 0, 0));
        assert!(dim > 20 && dim < bright / 3, "{dim} of {bright}");
        assert_eq!(shine(Color::rgb(0, 0, 0)).0, 0, "a dark lamp throws none");
    }

    #[test]
    fn nothing_outside_the_damage_is_touched() {
        let clip = Rect::new(0, 0, 36, 60);
        let s = lit(clip);
        assert!((36..80).all(|x| (0..60).all(|y| at(&s, x, y) == 0)));
        assert!(at(&s, 35, 30) > 0);
    }
}
