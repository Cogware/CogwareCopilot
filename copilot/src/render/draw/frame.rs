// SPDX-License-Identifier: GPL-3.0-only
//! An outline drawn just inside a node: a hairline, a heavier stroke, or one
//! with its corners rounded.

use crate::trig::TURN;
use crate::{Color, Rect, Surface};

use super::fill_clipped;
use crate::render::stroke_rect;

/// Draw the outline of `at`, `width` thick and with corners of `radius`,
/// clipped to `clip`.
pub(super) fn frame<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    color: Color,
    width: u32,
    radius: u32,
    antialias: bool,
) {
    if color.is_transparent() || at.is_empty() {
        return;
    }
    let (w, h) = (at.size.w, at.size.h);
    // No thicker than half the box, past which the two sides meet.
    let t = width.clamp(1, (w.min(h)).div_ceil(2));
    let r = radius.min(w.min(h) / 2);
    // The positioned-by-the-widget, confined-to-the-damage hairline, which
    // is one call when the two coincide.
    if t == 1 && r == 0 && clip.contains_rect(at) {
        stroke_rect(surface, at, color);
        return;
    }
    let (left, top, right, bottom) = (at.left(), at.top(), at.right(), at.bottom());
    let (ti, ri) = (t as i32, r as i32);
    // The straight runs stop short of the corners by the radius, or by the
    // stroke where the corners are square so that none is painted twice.
    let run = w.saturating_sub(2 * r);
    fill_clipped(surface, Rect::new(left + ri, top, run, t), clip, color);
    fill_clipped(
        surface,
        Rect::new(left + ri, bottom - ti, run, t),
        clip,
        color,
    );
    let inset = if r > 0 { ri } else { ti };
    let rise = h.saturating_sub(2 * inset as u32);
    fill_clipped(surface, Rect::new(left, top + inset, t, rise), clip, color);
    fill_clipped(
        surface,
        Rect::new(right - ti, top + inset, t, rise),
        clip,
        color,
    );
    if r == 0 {
        return;
    }
    let (outer, inner) = (r as f32, (r.saturating_sub(t)) as f32);
    let quarter = TURN / 4;
    // Clockwise from three o'clock: the corner at the bottom-right first.
    // Each carries the quarter of the box it is confined to, so a corner's
    // soft edge cannot blend over a straight run already painted. The
    // quarter is named rather than worked out from the centre, because at
    // half the box the four centres coincide.
    let corners = [
        ((right - ri, bottom - ri), (right - ri, bottom - ri), 0),
        ((left + ri, bottom - ri), (left, bottom - ri), quarter),
        ((left + ri, top + ri), (left, top), 2 * quarter),
        ((right - ri, top + ri), (right - ri, top), 3 * quarter),
    ];
    for ((cx, cy), (qx, qy), from) in corners {
        let Some(corner) = Rect::new(qx, qy, r, r).intersection(clip) else {
            continue;
        };
        let centre = (cx as f32, cy as f32);
        crate::render::aa::arc(
            surface, corner, centre, inner, outer, from, quarter, color, antialias,
        );
    }
}
