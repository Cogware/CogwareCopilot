// SPDX-License-Identifier: GPL-3.0-only
//! A glyph blended by how much of each pixel it covers.
//!
//! The glyph's coverage is interpolated between the centres of its own pixels
//! and then steepened about a half, so that whatever the magnification an edge
//! fades over about one pixel of the screen. A straight edge of a one-bit
//! glyph therefore stays where it was and stays hard, and only a staircase is
//! redrawn, as the diagonal it stood for. All of it is integer arithmetic, and
//! a pixel inside a stroke or clear of one costs a multiply and two
//! comparisons.

use crate::font::Font;
use crate::render::fill_rect;
use crate::{Color, Rect, Surface};

/// The most pixels queued before they are blended.
const RUN_LEN: usize = 64;

/// The shortest run of fully covered pixels worth a fill of its own.
///
/// A shorter one rides along with the edge pixels either side of it in one
/// blend, because the stem of a small glyph is two pixels between two edges
/// and three calls for them cost more than the blending saved.
const FILL_MIN: usize = 4;

/// One row's pixels, gathered into as few calls as they will go: partly
/// covered ones queued in `buf` from `start`, then `solid` covered fully.
struct Row<'s, S: Surface + ?Sized> {
    surface: &'s mut S,
    y: i32,
    color: Color,
    start: i32,
    len: usize,
    solid: usize,
    buf: [Color; RUN_LEN],
}

impl<S: Surface + ?Sized> Row<'_, S> {
    /// Queue pixel `x`, covered `alpha` parts in 255. Every pixel of the row
    /// is pushed in turn, so what is queued is always contiguous.
    fn push(&mut self, x: i32, alpha: u32) {
        if alpha == 0 {
            self.flush();
            return;
        }
        if self.len == 0 && self.solid == 0 {
            self.start = x;
        }
        if alpha >= 255 {
            self.solid += 1;
            return;
        }
        if self.solid >= FILL_MIN || self.len + self.solid >= RUN_LEN {
            self.flush();
            self.start = x;
        }
        self.absorb();
        // Ink is written, not blended, whatever alpha its colour carries, so
        // an edge fades by coverage alone and meets the fill beside it.
        self.buf[self.len] = Color::rgba(self.color.r, self.color.g, self.color.b, alpha as u8);
        self.len += 1;
    }

    /// Move the fully covered pixels into the queue, as opaque ones.
    fn absorb(&mut self) {
        let ink = Color::rgb(self.color.r, self.color.g, self.color.b);
        self.buf[self.len..self.len + self.solid].fill(ink);
        self.len += self.solid;
        self.solid = 0;
    }

    /// Paint whatever is queued.
    fn flush(&mut self) {
        // Only beside an edge: a run with none is a fill however short.
        if self.len > 0 && self.solid < FILL_MIN && self.len + self.solid <= RUN_LEN {
            self.absorb();
        }
        if self.len > 0 {
            self.surface
                .blend_span(self.start, self.y, &self.buf[..self.len]);
        }
        if self.solid > 0 {
            let x = self.start + self.len as i32;
            let run = Rect::new(x, self.y, self.solid as u32, 1);
            fill_rect(self.surface, run, self.color);
        }
        self.len = 0;
        self.solid = 0;
    }
}

/// Draw the glyph for `ch` with its cell's corner at (`pen`, `top`), each of
/// its pixels `mag` across, inside `clip`, which must lie within the surface.
///
/// Nothing outside the magnified cell is painted, so the text occupies the
/// box it does unsmoothed.
#[allow(clippy::too_many_arguments)] // A glyph, where it goes and how it is inked.
pub(super) fn glyph<S: Surface + ?Sized>(
    surface: &mut S,
    font: &Font<'_>,
    ch: char,
    pen: i32,
    top: i32,
    mag: i32,
    clip: Rect,
    color: Color,
) {
    let x_from = pen.max(clip.left());
    let x_to = (pen + i32::from(font.cell_w) * mag).min(clip.right());
    let y_from = top.max(clip.top());
    let y_to = (top + i32::from(font.cell_h) * mag).min(clip.bottom());
    if x_from >= x_to || y_from >= y_to {
        return;
    }

    // Positions are counted in half screen pixels from the centre of the
    // glyph's first pixel, so `span` of them separate two of its pixels.
    let span = 2 * mag;
    // Interpolated coverage runs from nothing to `255 * span * span`. These
    // are the values the steepened ramp starts and ends at: half of that,
    // less and plus half a screen pixel's worth of slope.
    let lo = 510 * mag * (mag - 1);
    let hi = 510 * mag * (mag + 1);
    // The one division, made here and not per pixel: 16.16 fixed point.
    let slope = (255u64 << 16) / (hi - lo) as u64;

    // Outside the cell there is no ink, which is what stops a stroke that
    // touches the cell's edge from fading across it.
    let at = |x: i32, y: i32| -> i32 {
        if x < 0 || y < 0 {
            0
        } else {
            i32::from(font.coverage(ch, x as u32, y as u32))
        }
    };

    // A one-bit glyph draws a diagonal as pixels touching at their corners.
    // Interpolated plainly the stroke would pinch to nothing at each touch,
    // so between such a pair the coverage is a ridge along the line joining
    // them instead, which leaves the stroke one even band.
    let stepped = !font.has_coverage();

    for y in y_from..y_to {
        let v = 2 * (y - top) + 1 - mag;
        let (row, fy) = (v.div_euclid(span), v.rem_euclid(span));
        // Glyph column `x` where this row crosses it: the pixel above the
        // row and the one below, which a row through the upper one's centre
        // does not reach.
        let pair = |x: i32| -> (i32, i32) {
            let lower = if fy == 0 { 0 } else { at(x, row + 1) };
            (at(x, row), lower)
        };
        // Coverage along the row between two columns: at the left one, at
        // the right one, and which way a ridge between them runs, if any.
        let between = |l: (i32, i32), r: (i32, i32)| -> (i32, i32, i32) {
            let ridge = match (l, r) {
                _ if !stepped => 0,
                ((255, 0), (0, 255)) => 1,
                ((0, 255), (255, 0)) => -1,
                _ => 0,
            };
            let down = |(upper, lower): (i32, i32)| upper * (span - fy) + lower * fy;
            (down(l), down(r), ridge)
        };

        let u = 2 * (x_from - pen) + 1 - mag;
        let (mut col, mut fx) = (u.div_euclid(span), u.rem_euclid(span));
        let (mut near, mut far) = (pair(col), pair(col + 1));
        let (mut left, mut right, mut ridge) = between(near, far);
        let mut out = Row {
            surface: &mut *surface,
            y,
            color,
            start: 0,
            len: 0,
            solid: 0,
            buf: [Color::TRANSPARENT; RUN_LEN],
        };
        for x in x_from..x_to {
            let value = match ridge {
                0 => left * (span - fx) + right * fx,
                1 => 255 * span * (span - (fx - fy).abs()),
                _ => 255 * span * (span - (fx + fy - span).abs()),
            };
            let alpha = if value <= lo {
                0
            } else if value >= hi {
                255
            } else {
                (((value - lo) as u64 * slope) >> 16) as u32
            };
            out.push(x, alpha);

            fx += 2;
            if fx >= span {
                fx -= span;
                col += 1;
                near = far;
                far = pair(col + 1);
                (left, right, ridge) = between(near, far);
            }
        }
        out.flush();
    }
}
