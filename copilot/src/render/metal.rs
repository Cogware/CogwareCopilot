// SPDX-License-Identifier: GPL-3.0-only
//! A brushed metal surface: one colour, streaked along the way it was
//! brushed and brightest where it catches the light.
//!
//! The streaks are a fixed function of how far down the widget a line is, so
//! a partial repaint draws the same metal as a whole one and nothing is
//! stored.

use crate::widget::mech::Metal;
use crate::{Color, Rect, Surface};

use super::gradient::mix;
use super::outline::fill_outline;

/// How much of the way to white or black the strongest streak goes, in
/// 256ths, at a `grain` of one.
const GRAIN_REACH: i32 = 46;

/// How much of the way to white the middle of the sheen goes, at a `sheen`
/// of one.
const SHEEN_REACH: i32 = 120;

/// A number from -256 to 256 that looks unrelated to its neighbours'.
fn scatter(n: u32) -> i32 {
    let mut h = n.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    ((h >> 23) as i32) - 256
}

/// The colour of brushed line `line` of `lines`.
fn brushed(look: &Metal, line: u32, lines: u32) -> Color {
    let unit = |f: f32| {
        if f.is_nan() {
            0
        } else {
            (f.clamp(0.0, 1.0) * 256.0) as i32
        }
    };
    // Fine scratches over broader bands, which is what a brush leaves.
    let streak = (scatter(line) + scatter(line / 3) + 2 * scatter(line / 9 + 7919)) / 4;
    let grain = streak * unit(look.grain) / 256 * GRAIN_REACH / 256;
    // A soft band of light a third of the way along, fading either side.
    let along = (i64::from(line) * 512 / i64::from(lines.max(1))) as i32 - 170;
    let glow = (256 - along.abs() * 256 / 342).max(0);
    let sheen = glow * unit(look.sheen) / 256 * SHEEN_REACH / 256;
    let lift = grain + sheen;
    if lift >= 0 {
        mix(
            look.color,
            Color::rgba(255, 255, 255, look.color.a),
            lift,
            256,
        )
    } else {
        mix(look.color, Color::rgba(0, 0, 0, look.color.a), -lift, 256)
    }
}

/// Draw `look` in the box `at`, clipped to `clip`: the whole box, or the
/// shape its `points` outline.
pub fn metal<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    look: &Metal,
    antialias: bool,
) {
    let Some(area) = at.intersection(clip).and_then(|a| super::clip(surface, a)) else {
        return;
    };
    if area.is_empty() || look.color.is_transparent() {
        return;
    }
    let outline = &look.outline;
    let shaped = !outline.is_box() || outline.is_cut();
    let (w, h) = (
        (at.size.w as i32 - 1).max(0) as f32,
        (at.size.h as i32 - 1).max(0) as f32,
    );
    let unit = |f: f32| if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
    let corners = super::plot::box_corners(at);
    let vertex = |i: usize| {
        if outline.is_box() {
            return corners[i];
        }
        let (fx, fy) = outline.points[i];
        (
            at.left() as f32 + unit(fx) * w,
            at.top() as f32 + unit(fy) * h,
        )
    };
    let n = outline.len();
    // Cut once: every brushed line below fills the same shape.
    let cut = super::corner::finished(vertex, n, outline, at);
    // One brushed line at a time: a row, or a column for metal brushed up
    // and down.
    let (first, end, lines) = if look.vertical {
        (area.left(), area.right(), at.size.w)
    } else {
        (area.top(), area.bottom(), at.size.h)
    };
    for at_line in first..end {
        let line = (at_line - if look.vertical { at.left() } else { at.top() }) as u32;
        let color = brushed(look, line, lines);
        let slice = if look.vertical {
            Rect::new(at_line, area.top(), 1, area.size.h)
        } else {
            Rect::new(area.left(), at_line, area.size.w, 1)
        };
        match &cut {
            _ if !shaped => super::fill_rect(surface, slice, color),
            Some(cut) => {
                fill_outline(surface, slice, |i| cut.at(i), cut.len(), color, antialias);
            }
            None => fill_outline(surface, slice, vertex, n, color, antialias),
        }
    }
}

#[cfg(test)]
mod tests;
