// SPDX-License-Identifier: GPL-3.0-only
//! A rectangle whose edges fall between pixels.

use super::*;

/// Fill the rectangle from (`x0`, `y0`) to (`x1`, `y1`), edges fractional.
///
/// A cell 3.2 pixels wide is drawn three pixels wide and a fifth of a
/// fourth, so a row of them looks even because it is. With `aa` off the
/// edges are rounded to the nearest pixel instead.
#[allow(clippy::too_many_arguments)] // Two corners, a colour, a clip and a switch.
pub fn frac_rect<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
    aa: bool,
) {
    // Written this way round so a NaN edge fails the test and draws nothing.
    if color.is_transparent() || !above(x1, x0) || !above(y1, y0) {
        return;
    }
    let Some(clip) = clip_to_surface(surface, clip) else {
        return;
    };
    if !aa {
        // In i64: a box at the far end of the coordinate range has edges
        // whose difference does not fit an i32.
        let edge = |v: f32| i64::from(round_i(v));
        let (l, t, r, b) = (edge(x0), edge(y0), edge(x1), edge(y1));
        let w = (r - l).clamp(0, i64::from(u32::MAX)) as u32;
        let h = (b - t).clamp(0, i64::from(u32::MAX)) as u32;
        if w > 0
            && h > 0
            && let Some(v) = Rect::new(l as i32, t as i32, w, h).intersection(clip)
        {
            fill_rect(surface, v, color);
        }
        return;
    }
    let whole = Primitive::Rect {
        left: x0,
        top: y0,
        right: x1,
        bottom: y1,
    };
    if surface.draw_primitive(whole, clip, color, true) {
        return;
    }
    let rows = floor_i(y0).max(clip.top())..ceil_i(y1).min(clip.bottom());
    let cols = floor_i(x0).max(clip.left())..ceil_i(x1).min(clip.right());
    if rows.is_empty() || cols.is_empty() {
        return;
    }
    // The columns wholly inside, which a full row fills as a span.
    let (li, ri) = (ceil_i(x0).max(cols.start), floor_i(x1).min(cols.end));
    for y in rows {
        let cy = overlap(y as f32, y as f32 + 1.0, y0, y1);
        if cy <= 0.0 {
            continue;
        }
        if cy < 1.0 {
            // A partial row: every pixel in it is an edge pixel.
            let mut run = Run::new(surface, y);
            for x in cols.clone() {
                let cx = overlap(x as f32, x as f32 + 1.0, x0, x1);
                if cx <= 0.0 {
                    run.flush();
                } else {
                    run.push(x, at_coverage(color, cx * cy));
                }
            }
            run.flush();
            continue;
        }
        // The edge columns, each at most one pixel. One column wide, they
        // are the same pixel, and blending it twice would leave it brighter
        // than its coverage: a rectangle thinner than a pixel, or one a clip
        // has cut down to its last column.
        let last = cols.end - 1;
        let edge = |surface: &mut S, x: i32| {
            let cx = overlap(x as f32, x as f32 + 1.0, x0, x1);
            if (x < li || x >= ri) && cx > 0.0 {
                surface.blend_span(x, y, &[at_coverage(color, cx)]);
            }
        };
        // Left to right, which a surface that slides a row by part of a
        // pixel needs to see where one run ends and the next begins.
        edge(surface, cols.start);
        if ri > li {
            fill_rect(surface, Rect::new(li, y, (ri - li) as u32, 1), color);
        }
        if last != cols.start {
            edge(surface, last);
        }
    }
}
