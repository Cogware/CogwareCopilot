// SPDX-License-Identifier: GPL-3.0-only
//! The smooth bar: a track with a fill grown along it.

use crate::render::aa;
use crate::widget::Zone;
use crate::{Color, Rect, Surface};

use super::{clamp01, fill_clipped};

/// Draw a bar filled to `value`, banded by `zones`.
///
/// A vertical bar grows upward from the bottom edge, a horizontal one
/// rightward from the left.
#[allow(clippy::too_many_arguments)] // Every one is a distinct bar property.
pub(super) fn bar<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    value: f32,
    fill: Color,
    track: Color,
    zones: &[Zone],
    vertical: bool,
    antialias: bool,
) {
    let v = clamp01(value);

    if !track.is_transparent() {
        fill_clipped(surface, at, clip, track);
    }
    if fill.is_transparent() {
        return;
    }

    let mut band = |from: f32, to: f32, colour: Color| {
        if to <= from || colour.is_transparent() {
            return;
        }
        let (l, t, r, b) = (
            at.left() as f32,
            at.top() as f32,
            at.right() as f32,
            at.bottom() as f32,
        );
        let (x0, y0, x1, y1) = if vertical {
            (l, b - at.size.h as f32 * to, r, b - at.size.h as f32 * from)
        } else {
            (l + at.size.w as f32 * from, t, l + at.size.w as f32 * to, b)
        };
        if antialias {
            // The leading edge lands where the value puts it, to a fraction
            // of a pixel, so a slow sweep moves smoothly rather than one
            // whole pixel at a time.
            aa::frac_rect(surface, clip, x0, y0, x1, y1, colour, true);
            return;
        }
        // Each edge is truncated, not the distance between them, so a band
        // ends on the pixel the next one starts on.
        let (left, top) = (x0 as i32, y0 as i32);
        let span = |near: i32, far: f32| (i64::from(far as i32) - i64::from(near)).max(0) as u32;
        let rect = Rect::new(left, top, span(left, x1), span(top, y1));
        if !rect.is_empty() {
            fill_clipped(surface, rect, clip, colour);
        }
    };

    // The fill in bands, each running from where it starts to wherever the
    // next begins or the reading stops, whichever comes first.
    let mut from = 0.0f32;
    let mut colour = fill;
    for z in zones {
        let at_frac = clamp01(z.at);
        if at_frac >= v {
            break;
        }
        if at_frac > from {
            band(from, at_frac, colour);
            from = at_frac;
        }
        colour = z.color;
    }
    band(from, v, colour);
}
