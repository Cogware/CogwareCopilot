// SPDX-License-Identifier: GPL-3.0-only
//! A panel with rounded corners.

use crate::render::aa;
use crate::{Color, Primitive, Rect, Surface};

use super::fill_clipped;

/// Fill `at` with its corners rounded by `radius`.
///
/// One span per row rather than four quarter-discs and three rectangles,
/// which would leave seams where the pieces meet.
pub(in crate::render) fn round_rect<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    radius: u32,
    color: Color,
    antialias: bool,
) {
    let (w, h) = (at.size.w, at.size.h);
    // A radius past half the shorter side would make the corner arcs overlap
    // and the middle of the shape vanish.
    let r = radius.min(w / 2).min(h / 2) as i32;
    if r <= 0 {
        fill_clipped(surface, at, clip, color);
        return;
    }
    if color.is_transparent() {
        return;
    }
    // Offered whole: hardware draws the corners as it draws a dial.
    let whole = Primitive::RoundRect {
        left: at.left() as f32,
        top: at.top() as f32,
        right: at.right() as f32,
        bottom: at.bottom() as f32,
        radius: r as f32,
    };
    if let Some(area) = clip
        .intersection(at)
        .and_then(|a| crate::render::clip(surface, a))
        && surface.draw_primitive(whole, area, color, antialias)
    {
        return;
    }
    if antialias {
        // Only the corner rows are sampled, against the four corner discs;
        // the rows between them are plain spans.
        let Some(inside_clip) = clip.intersection(at) else {
            return;
        };
        let (l, t, rt, b) = (
            at.left() as f32,
            at.top() as f32,
            at.right() as f32,
            at.bottom() as f32,
        );
        let rf = r as f32;
        let inside = |px: f32, py: f32| {
            let cx = if px < l + rf {
                l + rf
            } else if px > rt - rf {
                rt - rf
            } else {
                return true;
            };
            let cy = if py < t + rf {
                t + rf
            } else if py > b - rf {
                b - rf
            } else {
                return true;
            };
            let (vx, vy) = (px - cx, py - cy);
            vx * vx + vy * vy <= rf * rf
        };
        for y in inside_clip.top()..inside_clip.bottom() {
            if y < at.top() + r || y >= at.bottom() - r {
                aa::shade_row(
                    surface,
                    inside_clip,
                    y,
                    at.left(),
                    at.right(),
                    color,
                    &inside,
                    true,
                );
            } else {
                fill_clipped(surface, Rect::new(at.left(), y, w, 1), clip, color);
            }
        }
        return;
    }

    for y in 0..h as i32 {
        let inset = corner_inset(r, h as i32, y);
        let span = Rect::new(
            at.left() + inset,
            at.top() + y,
            (w as i32 - 2 * inset).max(0) as u32,
            1,
        );
        fill_clipped(surface, span, clip, color);
    }
}

/// How far in from each side row `y` of a box `h` tall starts once its
/// corners are rounded by `r`, drawn with hard edges. `r` is at most half
/// of either side.
pub(in crate::render) fn corner_inset(r: i32, h: i32, y: i32) -> i32 {
    // Distance from whichever end this row is near, or zero in the middle.
    let dy = if y < r {
        r - y
    } else if y >= h - r {
        y - (h - r) + 1
    } else {
        0
    };
    if dy > 0 {
        r - crate::trig::isqrt(r * r - dy * dy)
    } else {
        0
    }
}

/// Fill a `roundrect`: its outline when it has one, or else its box, with
/// the corners of either cut as the outline says.
pub(in crate::render) fn block<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    outline: &crate::widget::outline::Outline,
    color: Color,
    antialias: bool,
) {
    if color.is_transparent() {
        return;
    }
    // One radius all round a plain box is the common case, and the only one
    // hardware takes whole.
    if outline.is_box() && outline.corners.is_empty() {
        round_rect(surface, at, clip, outline.radius, color, antialias);
    } else {
        crate::render::plot::shape(surface, at, clip, outline, color, antialias);
    }
}
