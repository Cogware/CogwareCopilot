// SPDX-License-Identifier: GPL-3.0-only
//! The dark inner edge of a widget set back behind its surround, as a
//! display is behind the printed face it shows through.
//!
//! Drawn over the widget and whatever it holds, darkest against the edge
//! and gone within the given width. The edges nearest the light are the
//! ones the surround shades most, which is what tells the eye which way
//! the step goes.

use crate::trig::ONE;
use crate::widget::shadow::toward;
use crate::{Color, Rect, Surface};

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// How much of the shade an edge facing away from the light still gets,
/// out of 256: the surround stands proud of it on every side.
const AMBIENT: i32 = 72;

/// How bright the lit lip is where it faces the light squarely, out of 256.
const LIP: i32 = 44;

/// Shade the inner edge of `at`, `width` pixels deep, lit from `light`
/// degrees clockwise from twelve o'clock, clipped to `clip`.
pub(super) fn sunk<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    width: u32,
    color: Color,
    light: i32,
) {
    let Some(area) = at.intersection(clip) else {
        return;
    };
    let deep = width.min(64).min(at.size.w / 2).min(at.size.h / 2) as i32;
    if deep == 0 || color.is_transparent() {
        return;
    }
    let (lx, ly) = toward(light);
    // How strongly each edge is shaded, out of 256.
    let facing = |toward_light: i32| AMBIENT + (256 - AMBIENT) * toward_light.max(0) / ONE;
    let (top, bottom) = (facing(-ly), facing(ly));
    let (left, right) = (facing(-lx), facing(lx));
    // The shade `into` pixels in from an edge of strength `edge`: a square
    // fall, so most of it sits hard against the edge.
    let shade = |into: i32, edge: i32| {
        if into >= deep {
            return 0;
        }
        let near = deep - into;
        edge * near * near / (deep * deep)
    };
    let ink = |cover: i32| {
        let a = (i32::from(color.a) * cover.clamp(0, 256)) >> 8;
        Color::rgba(color.r, color.g, color.b, a as u8)
    };

    // The cut edge of the surround on the sides away from the light catches
    // it: a thin bright line there is what shows the step on a window too
    // dark for any shade to show against.
    let lip = (deep / 6).max(1);
    let catch = |toward_light: i32| LIP * toward_light.max(0) / ONE;
    let (lit_bottom, lit_right) = (catch(-ly), catch(-lx));
    let (lit_top, lit_left) = (catch(ly), catch(lx));
    let lit = |x: i32, y: i32| {
        let mut most = 0;
        for (into, edge) in [
            (at.bottom() - 1 - y, lit_bottom),
            (y - at.top(), lit_top),
            (at.right() - 1 - x, lit_right),
            (x - at.left(), lit_left),
        ] {
            if into < lip {
                most = most.max(edge);
            }
        }
        most
    };

    let down = |y: i32| shade(y - at.top(), top).max(shade(at.bottom() - 1 - y, bottom));
    let ink_at = |x: i32, y: i32, down: i32| {
        let shine = lit(x, y);
        if shine > 0 {
            return Color::rgba(255, 255, 255, shine.min(255) as u8);
        }
        let across = shade(x - at.left(), left).max(shade(at.right() - 1 - x, right));
        ink(down.max(across))
    };
    // Between the sides' shades a row is one colour, and between the top's
    // and the bottom's that colour is nothing: only the frame is worked out.
    let (inner_left, inner_right) = (at.left() + deep, at.right() - deep);
    let (inner_top, inner_bottom) = (at.top() + deep, at.bottom() - deep);
    let sides = [
        (area.left(), area.right().min(inner_left)),
        (area.left().max(inner_right), area.right()),
    ];
    for (from, to) in sides {
        // At most `RUN_LEN`, as deep as a shade ever is.
        let count = (to - from).clamp(0, RUN_LEN as i32) as usize;
        if count == 0 {
            continue;
        }
        let mut run = [Color::TRANSPARENT; RUN_LEN];
        let run = &mut run[..count];
        // The rows between the top's shade and the bottom's are all alike.
        let mut alike = false;
        for y in area.top()..area.bottom() {
            let between = y >= inner_top && y < inner_bottom;
            if !(between && alike) {
                let down = down(y);
                for (x, slot) in (from..).zip(run.iter_mut()) {
                    *slot = ink_at(x, y, down);
                }
                alike = between;
            }
            if run.iter().any(|c| c.a != 0) {
                surface.blend_span(from, y, run);
            }
        }
    }
    let (from, to) = (area.left().max(inner_left), area.right().min(inner_right));
    if from >= to {
        return;
    }
    let ends = [
        (area.top(), area.bottom().min(inner_top)),
        (area.top().max(inner_bottom), area.bottom()),
    ];
    for y in ends.into_iter().flat_map(|(from, to)| from..to) {
        let color = ink_at(from, y, down(y));
        if color.a != 0 {
            surface.blend_run(from, y, (to - from) as u32, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemorySurface, PixelFormat, Size};

    fn shaded(light: i32, clip: Rect) -> MemorySurface {
        let mut s = MemorySurface::new(Size { w: 40, h: 40 }, PixelFormat::Bgrx8888);
        s.clear(Color::WHITE);
        sunk(
            &mut s,
            Rect::new(5, 5, 30, 30),
            clip,
            6,
            Color::BLACK,
            light,
        );
        s
    }

    fn at(s: &MemorySurface, x: usize, y: usize) -> u8 {
        s.pixels()[y * s.stride() + x * 4]
    }

    const ALL: Rect = Rect::new(0, 0, 40, 40);

    #[test]
    fn the_edge_is_darkest_against_the_surround_and_the_middle_is_untouched() {
        let s = shaded(315, ALL);
        assert!(at(&s, 20, 5) < at(&s, 20, 8), "not darkest at the edge");
        assert!(at(&s, 20, 8) < at(&s, 20, 11));
        assert_eq!(at(&s, 20, 11), 255);
        assert_eq!(at(&s, 20, 20), 255);
    }

    #[test]
    fn the_edges_nearest_the_light_are_shaded_most() {
        let s = shaded(315, ALL);
        assert!(at(&s, 20, 5) < at(&s, 20, 34), "top no darker than bottom");
        assert!(at(&s, 5, 20) < at(&s, 34, 20), "left no darker than right");
        assert!(at(&s, 20, 33) < 255, "the far edge has no shade at all");
        let s = shaded(135, ALL);
        assert!(at(&s, 20, 33) < at(&s, 20, 6));
    }

    #[test]
    fn nothing_outside_the_widget_or_the_damage_is_touched() {
        let clip = Rect::new(0, 0, 12, 40);
        let s = shaded(315, clip);
        for y in 0..40 {
            for x in 0..40 {
                let inside = (5..12).contains(&x) && (5..35).contains(&y);
                assert!(inside || at(&s, x, y) == 255, "{x},{y}");
            }
        }
    }
}

#[cfg(test)]
mod lip_tests {
    use super::*;
    use crate::{MemorySurface, PixelFormat, Size};

    #[test]
    fn the_edges_away_from_the_light_carry_a_bright_line_on_a_dark_window() {
        let mut s = MemorySurface::new(Size { w: 40, h: 40 }, PixelFormat::Bgrx8888);
        let all = Rect::new(0, 0, 40, 40);
        sunk(&mut s, Rect::new(5, 5, 30, 30), all, 6, Color::BLACK, 315);
        let at = |x: usize, y: usize| s.pixels()[y * s.stride() + x * 4];
        assert!(at(20, 34) > 0 && at(34, 20) > 0, "no lip on the far edges");
        assert_eq!((at(20, 5), at(5, 20), at(20, 20)), (0, 0, 0));
    }
}
