// SPDX-License-Identifier: GPL-3.0-only
//! Antialiasing: shapes whose edge pixels are painted by how much of each the
//! shape covers.
//!
//! Coverage is measured by sampling a four-by-four grid inside each pixel, so
//! a shape need only answer whether a point is inside it; a rectangle with
//! fractional edges is the exception, its coverage an exact product of two
//! overlaps. Blending needs the pixel underneath, so [`Surface::blend_span`]
//! falls back to whole pixels where the surface cannot be read. Nothing here
//! uses `sqrt` or `floor`, neither of which `core` offers for `f32`.

use crate::surface::Primitive;
use crate::trig::{ONE, TURN, cos, isqrt, sin};
use crate::{Color, Rect, Surface};

use super::raster::{clip as clip_to_surface, fill_rect};

/// Samples per axis inside a pixel.
const SUB: i32 = 4;

/// Samples per pixel, which is full coverage.
const FULL: u32 = (SUB * SUB) as u32;

/// The most pixels a [`Run`] queues before blending them.
const RUN_LEN: usize = 128;

/// The largest integer not above `v`.
///
/// `as i32` truncates towards zero, which is a floor for positive values and
/// one too high for negative ones; a widget partly off the left edge has
/// negative coordinates and must round the same way as one in the middle.
#[must_use]
pub fn floor_i(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) > v { t - 1 } else { t }
}

/// The smallest integer not below `v`.
#[must_use]
pub fn ceil_i(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) < v { t + 1 } else { t }
}

/// `v` to the nearest integer, halves rounding up.
#[must_use]
pub fn round_i(v: f32) -> i32 {
    floor_i(v + 0.5)
}

/// Whether `a` is strictly greater than `b`, with NaN answering no.
///
/// Spelled out so that a NaN edge or radius reads as "nothing to draw" at the
/// call site rather than as a negated comparison.
fn above(a: f32, b: f32) -> bool {
    a.partial_cmp(&b) == Some(core::cmp::Ordering::Greater)
}

/// How much of `[a0, a1)` lies inside `[b0, b1)`.
fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

/// `color` at a fraction `cov` of its own opacity.
#[must_use]
pub fn at_coverage(color: Color, cov: f32) -> Color {
    if cov >= 1.0 {
        return color;
    }
    let a = (f32::from(color.a) * cov.max(0.0) + 0.5) as u8;
    Color::rgba(color.r, color.g, color.b, a)
}

/// How many of the samples in pixel (`x`, `y`) `inside` accepts.
///
/// The four corners and the centre are probed first and only a pixel whose
/// probes disagree is supersampled, which settles the interior of a span in
/// five calls rather than sixteen. That is exact only for locally convex
/// shapes, which a disc, a ring and a rotated rectangle all are.
fn samples(x: i32, y: i32, inside: &impl Fn(f32, f32) -> bool) -> u32 {
    // Corners pulled a hair inwards: a probe exactly on the boundary of an
    // abutting shape belongs to neither, and would make both edges disagree.
    const E: f32 = 1.0 / 64.0;
    let (fx, fy) = (x as f32, y as f32);
    // The centre guards the empty case, where a feature narrower than a pixel
    // diagonal could otherwise slip between the corners unnoticed.
    let first = inside(fx + 0.5, fy + 0.5);
    let unanimous = [
        (fx + E, fy + E),
        (fx + 1.0 - E, fy + E),
        (fx + E, fy + 1.0 - E),
        (fx + 1.0 - E, fy + 1.0 - E),
    ]
    .iter()
    .all(|&(px, py)| inside(px, py) == first);
    if unanimous {
        return if first { FULL } else { 0 };
    }

    let mut n = 0;
    for j in 0..SUB {
        for i in 0..SUB {
            let px = x as f32 + (2 * i + 1) as f32 / (2 * SUB) as f32;
            let py = y as f32 + (2 * j + 1) as f32 / (2 * SUB) as f32;
            if inside(px, py) {
                n += 1;
            }
        }
    }
    n
}

/// Pixels queued for one row, blended in runs.
///
/// A run rather than a pixel at a time: on a memory-mapped framebuffer the
/// row is fetched once per call, and one call per pixel fetches it once per
/// pixel.
pub struct Run<'s, S: Surface + ?Sized> {
    surface: &'s mut S,
    y: i32,
    start: i32,
    buf: [Color; RUN_LEN],
    len: usize,
    /// Whether every pixel queued is the first one's colour, as the inside
    /// of a shape is, which a surface can be handed as one colour.
    flat: bool,
}

impl<'s, S: Surface + ?Sized> Run<'s, S> {
    /// A run on row `y`, empty.
    pub fn new(surface: &'s mut S, y: i32) -> Self {
        Self {
            surface,
            y,
            start: 0,
            buf: [Color::TRANSPARENT; RUN_LEN],
            len: 0,
            flat: true,
        }
    }

    /// Queue `color` for pixel `x`, which must not be left of the last one.
    pub fn push(&mut self, x: i32, color: Color) {
        if self.len == self.buf.len() || (self.len > 0 && self.start + self.len as i32 != x) {
            self.flush();
        }
        if self.len == 0 {
            self.start = x;
        }
        self.flat &= color == self.buf[0] || self.len == 0;
        self.buf[self.len] = color;
        self.len += 1;
    }

    /// Blend whatever is queued, and then `count` pixels of `color` from
    /// `x`.
    pub fn solid(&mut self, x: i32, count: u32, color: Color) {
        self.flush();
        self.surface.blend_run(x, self.y, count, color);
    }

    /// Blend whatever is queued.
    pub fn flush(&mut self) {
        if self.len > 1 && self.flat {
            self.surface
                .blend_run(self.start, self.y, self.len as u32, self.buf[0]);
        } else if self.len > 0 {
            self.surface
                .blend_span(self.start, self.y, &self.buf[..self.len]);
        }
        (self.len, self.flat) = (0, true);
    }
}

/// Shade the pixels `x0..x1` of row `y` by how much of each `inside` covers,
/// staying inside `clip`, which must already be inside the surface.
#[allow(clippy::too_many_arguments)] // A row, a span, a colour, a test and a switch.
pub fn shade_row<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    y: i32,
    x0: i32,
    x1: i32,
    color: Color,
    inside: &impl Fn(f32, f32) -> bool,
    antialias: bool,
) {
    if y < clip.top() || y >= clip.bottom() {
        return;
    }
    let (x0, x1) = (x0.max(clip.left()), x1.min(clip.right()));
    let mut run = Run::new(surface, y);
    for x in x0..x1 {
        // Without antialiasing a pixel is in or out by its centre: the same
        // walk and the same shape, with only the edge hard.
        let n = if antialias {
            samples(x, y, inside)
        } else if inside(x as f32 + 0.5, y as f32 + 0.5) {
            FULL
        } else {
            0
        };
        if n == 0 {
            run.flush();
        } else {
            run.push(x, at_coverage(color, n as f32 / FULL as f32));
        }
    }
    run.flush();
}

/// Draw a line from `a` to `b`, `width` wide with round ends.
///
/// The band of rows the line can touch is walked, and on each row only the
/// stretch near the line is sampled, so a long thin diagonal costs its
/// length times its width rather than the area of its bounding box.
pub fn line<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    a: (f32, f32),
    b: (f32, f32),
    width: f32,
    color: Color,
    antialias: bool,
) {
    if color.is_transparent() {
        return;
    }
    let Some(clip) = clip_to_surface(surface, clip) else {
        return;
    };
    // Offered whole: one primitive to hardware, length times width in
    // coverage tests to the sampler below.
    if surface.draw_primitive(Primitive::Line { a, b, width }, clip, color, antialias) {
        return;
    }
    let r = (width / 2.0).max(0.5);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    // Reciprocal once, not a division per sample: the projection below runs
    // at least five times for every pixel the line's band covers, and an
    // Xtensa LX7's FPU has no divide, so each one is a software routine.
    let inv_len2 = if len2 > 0.0 { 1.0 / len2 } else { 0.0 };
    let (min_x, max_x) = (a.0.min(b.0) - r, a.0.max(b.0) + r);
    let (min_y, max_y) = (a.1.min(b.1) - r, a.1.max(b.1) + r);
    let inside = |px: f32, py: f32| {
        let (ex, ey) = (px - a.0, py - a.1);
        let t = ((ex * dx + ey * dy) * inv_len2).clamp(0.0, 1.0);
        let (qx, qy) = (ex - t * dx, ey - t * dy);
        qx * qx + qy * qy <= r * r
    };
    // The slope and the half-reach are the same on every row, so their
    // divisions are lifted out of the row loop for the same reason.
    let steep = dy.abs() >= 1e-3;
    let slope = if steep { dx / dy } else { 0.0 };
    let half_reach = r * (1.0 + slope.abs()) + 1.0;
    let rows = floor_i(min_y).max(clip.top())..ceil_i(max_y).min(clip.bottom());
    for y in rows {
        let yc = y as f32 + 0.5;
        // Where the line crosses this row, and how far either side of that
        // the band reaches. The reach grows as the line flattens; for a flat
        // line it is the whole segment, which the endpoints already bound.
        let (lo, hi) = if steep {
            let xc = a.0 + (yc - a.1) * slope;
            ((xc - half_reach).max(min_x), (xc + half_reach).min(max_x))
        } else {
            (min_x, max_x)
        };
        shade_row(
            surface,
            clip,
            y,
            floor_i(lo),
            ceil_i(hi),
            color,
            &inside,
            antialias,
        );
    }
}

/// Fill a disc of radius `r` around `c`.
pub fn disc<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    c: (f32, f32),
    r: f32,
    color: Color,
    antialias: bool,
) {
    if color.is_transparent() || !above(r, 0.0) {
        return;
    }
    let Some(clip) = clip_to_surface(surface, clip) else {
        return;
    };
    if surface.draw_primitive(
        Primitive::Disc {
            centre: c,
            radius: r,
        },
        clip,
        color,
        antialias,
    ) {
        return;
    }
    let inside = |px: f32, py: f32| {
        let (vx, vy) = (px - c.0, py - c.1);
        vx * vx + vy * vy <= r * r
    };
    let rows = floor_i(c.1 - r).max(clip.top())..ceil_i(c.1 + r).min(clip.bottom());
    for y in rows {
        shade_row(
            surface,
            clip,
            y,
            floor_i(c.0 - r),
            ceil_i(c.0 + r),
            color,
            &inside,
            antialias,
        );
    }
}

/// Fill the part of the ring between `inner` and `outer` around `c` that
/// lies within `sweep` brads clockwise of `a0`.
///
/// The wedge test is two cross products, no angles: a point is past the
/// start ray and short of the end ray. A sweep beyond half a turn is the
/// complement of the smaller wedge, so that one is tested and inverted.
#[allow(clippy::too_many_arguments)] // A ring is a centre, two radii and a sweep.
pub fn arc<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    c: (f32, f32),
    inner: f32,
    outer: f32,
    a0: i32,
    sweep: i32,
    color: Color,
    antialias: bool,
) {
    if color.is_transparent() || !above(outer, 0.0) || sweep == 0 {
        return;
    }
    let Some(clip) = clip_to_surface(surface, clip) else {
        return;
    };
    let inner = inner.clamp(0.0, outer);
    // Clamped before the offer, so a backend never sees a ring whose hole is
    // bigger than the ring.
    if surface.draw_primitive(
        Primitive::Arc {
            centre: c,
            inner,
            outer,
            start: a0,
            sweep,
        },
        clip,
        color,
        antialias,
    ) {
        return;
    }
    let ray = |brad: i32| (cos(brad) as f32 / ONE as f32, sin(brad) as f32 / ONE as f32);
    let start = ray(a0);
    let end = ray(a0.saturating_add(sweep));
    let full = sweep.unsigned_abs() >= TURN as u32;
    let reflex = sweep.unsigned_abs() > (TURN / 2) as u32;
    let sign = if sweep < 0 { -1.0 } else { 1.0 };
    let cross = |ax: f32, ay: f32, bx: f32, by: f32| ax * by - ay * bx;
    let inside = |px: f32, py: f32| {
        let (vx, vy) = (px - c.0, py - c.1);
        let d2 = vx * vx + vy * vy;
        if d2 > outer * outer || d2 < inner * inner {
            return false;
        }
        if full {
            return true;
        }
        let after_start = cross(start.0, start.1, vx, vy) * sign >= 0.0;
        let before_end = cross(vx, vy, end.0, end.1) * sign >= 0.0;
        if reflex {
            after_start || before_end
        } else {
            after_start && before_end
        }
    };
    let rows = floor_i(c.1 - outer).max(clip.top())..ceil_i(c.1 + outer).min(clip.bottom());
    for y in rows {
        // The stretch of this row within the outer circle, and the hole in
        // the middle of it inside the inner one, so the sampling only visits
        // the ring itself. Integer square roots on pixel distances: a pixel
        // either side is slack enough for the fraction thrown away.
        let dy = (y as f32 + 0.5 - c.1).abs();
        let reach = |radius: f32| -> Option<i32> {
            let d = radius - dy;
            if d <= 0.0 {
                return None;
            }
            let r2 = (radius * radius - dy * dy).min(i32::MAX as f32 / 2.0) as i32;
            Some(isqrt(r2))
        };
        let Some(half) = reach(outer) else { continue };
        let (x0, x1) = (floor_i(c.0) - half - 1, ceil_i(c.0) + half + 1);
        match reach(inner) {
            Some(hole) if hole > 1 => {
                let (h0, h1) = (floor_i(c.0) - hole + 1, ceil_i(c.0) + hole - 1);
                shade_row(surface, clip, y, x0, h0, color, &inside, antialias);
                shade_row(surface, clip, y, h1, x1, color, &inside, antialias);
            }
            _ => shade_row(surface, clip, y, x0, x1, color, &inside, antialias),
        }
    }
}

mod rect;
pub use rect::frac_rect;

#[cfg(test)]
mod tests;
