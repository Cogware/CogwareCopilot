// SPDX-License-Identifier: GPL-3.0-only
//! A dial's metal rim and the face set back behind it.
//!
//! Both are shaded a pixel at a time from where the pixel sits about the
//! centre, in integers. Solid pixels are
//! written without reading the surface, and only the soft edge is blended.

use crate::trig::{ONE, isqrt};
use crate::widget::mech::{Bezel, Dial};
use crate::widget::shadow::toward;
use crate::{Color, Rect, Surface};

use super::gradient::mix;

/// The most pixels queued before they are written.
const RUN_LEN: usize = 128;

/// One row's pixels, written in runs that are either all solid or all soft.
struct Row<'s, S: Surface + ?Sized> {
    surface: &'s mut S,
    y: i32,
    start: i32,
    buf: [Color; RUN_LEN],
    len: usize,
}

impl<S: Surface + ?Sized> Row<'_, S> {
    fn push(&mut self, x: i32, color: Color) {
        let joins = self.len > 0
            && self.len < RUN_LEN
            && self.start + self.len as i32 == x
            && self.buf[0].is_opaque() == color.is_opaque();
        if !joins {
            self.flush();
            self.start = x;
        }
        self.buf[self.len] = color;
        self.len += 1;
    }

    fn flush(&mut self) {
        let run = &self.buf[..self.len];
        match run.first() {
            Some(c) if c.is_opaque() => self.surface.blit_span(self.start, self.y, run),
            Some(_) => self.surface.blend_span(self.start, self.y, run),
            None => {}
        }
        self.len = 0;
    }
}

/// A circle inscribed in a widget's box, in half pixels so that a box of even
/// size has its centre between two pixels.
#[derive(Clone, Copy)]
struct Round {
    cx: i64,
    cy: i64,
    /// The diameter in pixels, which is the radius in half pixels.
    r: i64,
}

impl Round {
    fn of(at: Rect) -> Self {
        Self {
            cx: 2 * i64::from(at.left()) + i64::from(at.size.w),
            cy: 2 * i64::from(at.top()) + i64::from(at.size.h),
            r: i64::from(at.size.w.min(at.size.h)),
        }
    }

    /// Pixel (`x`, `y`) from the centre, in half pixels.
    fn offset(&self, x: i32, y: i32) -> (i64, i64) {
        (
            2 * i64::from(x) + 1 - self.cx,
            2 * i64::from(y) + 1 - self.cy,
        )
    }

    /// The pixels of row `y` the circle can touch.
    fn span(&self, y: i32, area: Rect) -> core::ops::Range<i32> {
        let dy = 2 * i64::from(y) + 1 - self.cy;
        let reach = self.r * self.r - dy * dy;
        if reach < 0 {
            return 0..0;
        }
        // A pixel either side, which the edge's soft pixel may land on.
        let half = i64::from(isqrt(reach.min(i64::from(i32::MAX)) as i32)) / 2 + 2;
        let mid = self.cx.div_euclid(2);
        let lo = (mid - half).max(i64::from(area.left()));
        let hi = (mid + half).min(i64::from(area.right()));
        lo as i32..hi.max(lo) as i32
    }
}

/// How much of a pixel `d2` from the centre a disc of radius `r` covers, as
/// an alpha, both in half pixels. The distance to the edge is taken from the
/// squares, which is exact at the edge and needs no root.
fn coverage(r: i64, d2: i64, antialias: bool) -> u8 {
    if r <= 0 {
        return 0;
    }
    let a = ((r * r - d2) * 255 / (4 * r) + 128).clamp(0, 255) as u8;
    match (antialias, a >= 128) {
        (true, _) => a,
        (false, true) => 255,
        (false, false) => 0,
    }
}

fn faded(color: Color, alpha: u8) -> Color {
    Color::rgba(
        color.r,
        color.g,
        color.b,
        (u32::from(color.a) * u32::from(alpha) / 255) as u8,
    )
}

/// The area of `at` inside `clip` and the surface, if any.
fn visible<S: Surface + ?Sized>(surface: &S, at: Rect, clip: Rect) -> Option<Rect> {
    let area = super::clip(surface, at.intersection(clip)?)?;
    (!area.is_empty()).then_some(area)
}

/// Draw a metal ring just inside the circle inscribed in `at`.
///
/// The ring is rounded across its width: its outer half catches the light on
/// the side nearest it and its inner half on the side opposite.
pub fn bezel<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    look: &Bezel,
    antialias: bool,
) {
    let Some(area) = visible(surface, at, clip) else {
        return;
    };
    let round = Round::of(at);
    let inner = (round.r - 2 * i64::from(look.thickness)).max(0);
    let width = round.r - inner;
    if width <= 0 {
        return;
    }
    let (lx, ly) = toward(look.from);
    let (lx, ly) = (i64::from(lx), i64::from(ly));
    for y in area.top()..area.bottom() {
        let mut row = Row {
            surface,
            y,
            start: 0,
            buf: [Color::TRANSPARENT; RUN_LEN],
            len: 0,
        };
        for x in round.span(y, area) {
            let (dx, dy) = round.offset(x, y);
            let d2 = dx * dx + dy * dy;
            let outside = coverage(round.r, d2, antialias);
            let hole = coverage(inner, d2, antialias);
            let alpha = outside.min(255 - hole);
            if alpha == 0 {
                continue;
            }
            let d = i64::from(isqrt(d2.min(i64::from(i32::MAX)) as i32)).max(1);
            // Which way the surface leans across the ring, -256 at the hole
            // to 256 at the rim, and how squarely this side of the dial
            // faces the light.
            let lean = ((d - inner) * 512 / width - 256).clamp(-256, 256);
            let facing = ((dx * lx + dy * ly) * 256 / (d * i64::from(ONE))).clamp(-256, 256);
            let lit = (128 + lean * facing / 256).clamp(0, 256);
            row.push(x, faded(mix(look.dark, look.light, lit as i32, 256), alpha));
        }
        row.flush();
    }
}

/// Draw a face filling the circle inscribed in `at`, shading from its centre
/// to its edge, with the shadow a rim casts onto the side nearest the light.
pub fn dial<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    look: &Dial,
    antialias: bool,
) {
    let Some(area) = visible(surface, at, clip) else {
        return;
    };
    let round = Round::of(at);
    if round.r <= 0 {
        return;
    }
    // The shadow is the part of the face outside a disc moved away from the
    // light by its reach, fading over twice that.
    let reach = 2 * i64::from(look.recess).min(round.r / 2);
    let (lx, ly) = toward(look.from);
    let shift_x = -i64::from(lx) * reach / i64::from(ONE);
    let shift_y = -i64::from(ly) * reach / i64::from(ONE);
    let lit = round.r - reach;
    let dusk = look.recess_color;
    let ink = Color::rgb(dusk.r, dusk.g, dusk.b);
    for y in area.top()..area.bottom() {
        let mut row = Row {
            surface,
            y,
            start: 0,
            buf: [Color::TRANSPARENT; RUN_LEN],
            len: 0,
        };
        for x in round.span(y, area) {
            let (dx, dy) = round.offset(x, y);
            let d2 = dx * dx + dy * dy;
            let alpha = coverage(round.r, d2, antialias);
            if alpha == 0 {
                continue;
            }
            let along = (d2 * 256 / (round.r * round.r)).min(256) as i32;
            let mut color = mix(look.color, look.edge, along, 256);
            if reach > 0 {
                let (sx, sy) = (dx - shift_x, dy - shift_y);
                let depth = (sx * sx + sy * sy - lit * lit) * 256 / (4 * round.r * reach);
                let depth = depth.clamp(0, 256) * i64::from(dusk.a) / 255;
                color = mix(color, ink, depth as i32, 256);
            }
            row.push(x, faded(color, alpha));
        }
        row.flush();
    }
}

#[cfg(test)]
mod tests;
