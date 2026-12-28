// SPDX-License-Identifier: GPL-3.0-only
//! The tell-tale symbols, drawn from outlines rather than from pictures.
//!
//! Each is a short list of parts on a 100 by 100 grid, scaled to the largest
//! square that fits the lamp and centred in it, so one symbol serves a lamp
//! of any size without a bitmap per size. Every part is a simple outline
//! handed to the same fill a `polygon` uses, which is what lets a backend
//! that draws triangles draw these too.

mod art;
mod cabin;

use crate::trig::{self, ONE, TURN};
use crate::widget::Symbol;
use crate::widget::sweep::root;
use crate::{Color, Rect, Surface};

use super::outline::fill_outline;

/// The side of the grid the parts are drawn on.
const GRID: f32 = 100.0;

/// How many sides a full circle is drawn with. Its ring is this many points
/// out and as many back, which has to fit the fill's outline limit.
const ROUND: i32 = 30;

/// How many sides the round end of a stroke is drawn with.
const CAP: i32 = 12;

/// One piece of a symbol, in grid units.
#[derive(Clone, Copy)]
enum Part {
    /// A filled outline through the points.
    Fill(&'static [(u8, u8)]),
    /// A line of this width through the points, round at its ends and
    /// corners.
    Stroke(u8, &'static [(u8, u8)]),
    /// A filled disc: centre and radius.
    Disc(u8, u8, u8),
    /// Part of a ring: centre, radius to the middle of the line, the line's
    /// width, and the angles it runs between, in degrees clockwise from
    /// twelve o'clock.
    Arc(u8, u8, u8, u8, i32, i32),
}

/// Where grid coordinates land in a lamp.
#[derive(Clone, Copy)]
struct Place {
    left: f32,
    top: f32,
    scale: f32,
}

impl Place {
    fn point(self, x: f32, y: f32) -> (f32, f32) {
        (self.left + x * self.scale, self.top + y * self.scale)
    }

    /// The point `r` grid units from `(cx, cy)` at `degrees` clockwise from
    /// twelve o'clock.
    fn polar(self, cx: f32, cy: f32, r: f32, degrees: f32) -> (f32, f32) {
        let brads = (degrees * TURN as f32 / 360.0) as i32;
        let (s, c) = (
            trig::sin(brads) as f32 / ONE as f32,
            trig::cos(brads) as f32 / ONE as f32,
        );
        self.point(cx + r * s, cy - r * c)
    }
}

/// How a symbol's parts are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Solid parts filled, as the symbol is drawn on its own.
    Solid,
    /// Solid parts as outlines this many pixels thick; lines stay lines.
    Hollow(u32),
    /// Only the outlines of the solid parts, this thick: a printed edge to
    /// lay over the solid symbol.
    Rim(u32),
}

/// Draw `symbol` in `color`, as large as fits `at` and centred in it,
/// clipped to `clip`.
pub fn symbol<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    symbol: Symbol,
    color: Color,
    antialias: bool,
) {
    styled(surface, at, clip, symbol, color, Style::Solid, antialias);
}

/// [`symbol`] with its solid parts drawn as `style` says.
pub fn styled<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    symbol: Symbol,
    color: Color,
    style: Style,
    antialias: bool,
) {
    if color.is_transparent() {
        return;
    }
    let Some(area) = at.intersection(clip) else {
        return;
    };
    let side = at.size.w.min(at.size.h) as f32;
    if area.is_empty() || side < 1.0 {
        return;
    }
    let place = Place {
        left: at.left() as f32 + (at.size.w as f32 - side) / 2.0,
        top: at.top() as f32 + (at.size.h as f32 - side) / 2.0,
        scale: side / GRID,
    };
    // An outline's thickness is in pixels, and the parts are in grid units.
    let (lines, rim) = match style {
        Style::Solid => (true, None),
        Style::Hollow(px) => (true, Some(px.max(1) as f32 / place.scale / 2.0)),
        Style::Rim(px) => (false, Some(px.max(1) as f32 / place.scale / 2.0)),
    };
    let mut fill = |points: &[(f32, f32)]| {
        fill_outline(surface, area, |k| points[k], points.len(), color, antialias);
    };
    for part in art::parts(symbol) {
        match (*part, rim) {
            (Part::Fill(points), None) => {
                let mut out = [(0.0, 0.0); 32];
                let n = points.len().min(out.len());
                for (slot, &(x, y)) in out.iter_mut().zip(points) {
                    *slot = place.point(f32::from(x), f32::from(y));
                }
                fill(&out[..n]);
            }
            (Part::Fill(points), Some(half)) => path(place, points, half, true, &mut fill),
            (Part::Stroke(width, points), _) if lines => {
                path(place, points, f32::from(width) / 2.0, false, &mut fill);
            }
            (Part::Disc(x, y, r), None) => {
                let centre = (f32::from(x), f32::from(y));
                disc(place, centre, f32::from(r), ROUND, &mut fill);
            }
            (Part::Disc(x, y, r), Some(half)) => {
                let centre = (f32::from(x), f32::from(y));
                // Inside the disc's own edge, so a hollow one is no larger.
                let mid = (f32::from(r) - half).max(half);
                ring(place, centre, mid, half, 0, 360, &mut fill);
            }
            (Part::Arc(x, y, r, width, from, to), _) if lines => {
                let centre = (f32::from(x), f32::from(y));
                let half = f32::from(width) / 2.0;
                ring(place, centre, f32::from(r), half, from, to, &mut fill);
            }
            _ => {}
        }
    }
}

/// Fill a line `half` its width either side of `points`, round at its ends
/// and corners, joined back to its start when `closed`.
fn path(
    place: Place,
    points: &[(u8, u8)],
    half: f32,
    closed: bool,
    fill: &mut impl FnMut(&[(f32, f32)]),
) {
    let at = |i: usize| (f32::from(points[i].0), f32::from(points[i].1));
    for i in 0..points.len() {
        disc(place, at(i), half, CAP, fill);
        if i + 1 < points.len() {
            segment(place, at(i), at(i + 1), half, fill);
        } else if closed && points.len() > 2 {
            segment(place, at(i), at(0), half, fill);
        }
    }
}

/// Fill part of a ring about `centre`: `r` to the middle of the line, `half`
/// its width, between `from` and `to` degrees clockwise from twelve o'clock.
fn ring(
    place: Place,
    (cx, cy): (f32, f32),
    r: f32,
    half: f32,
    from: i32,
    to: i32,
    fill: &mut impl FnMut(&[(f32, f32)]),
) {
    let (inner, outer) = ((r - half).max(0.0), r + half);
    // A whole turn stops a hair short of closing: an outline that met
    // itself would no longer be a simple one.
    let sweep = ((to - from) as f32).clamp(0.0, 359.6);
    let steps = ((sweep / 360.0 * ROUND as f32) as i32).clamp(2, ROUND);
    let mut out = [(0.0, 0.0); 2 * (ROUND as usize + 1)];
    let mut n = 0;
    for (radius, backwards) in [(outer, false), (inner, true)] {
        for k in 0..=steps {
            let k = if backwards { steps - k } else { k };
            let angle = from as f32 + sweep * k as f32 / steps as f32;
            out[n] = place.polar(cx, cy, radius, angle);
            n += 1;
        }
    }
    fill(&out[..n]);
}

/// Fill a disc of `r` grid units about `centre` as a polygon of `sides`.
fn disc(
    place: Place,
    centre: (f32, f32),
    r: f32,
    sides: i32,
    fill: &mut impl FnMut(&[(f32, f32)]),
) {
    let mut out = [(0.0, 0.0); ROUND as usize];
    let sides = sides.clamp(3, ROUND);
    for k in 0..sides {
        let angle = 360.0 * k as f32 / sides as f32;
        out[k as usize] = place.polar(centre.0, centre.1, r, angle);
    }
    fill(&out[..sides as usize]);
}

/// Fill the straight part of a stroke from `a` to `b`, `half` its width
/// either side.
fn segment(
    place: Place,
    a: (f32, f32),
    b: (f32, f32),
    half: f32,
    fill: &mut impl FnMut(&[(f32, f32)]),
) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = root(dx * dx + dy * dy);
    if len <= 0.0 {
        return;
    }
    let (ox, oy) = (-dy / len * half, dx / len * half);
    fill(&[
        place.point(a.0 - ox, a.1 - oy),
        place.point(b.0 - ox, b.1 - oy),
        place.point(b.0 + ox, b.1 + oy),
        place.point(a.0 + ox, a.1 + oy),
    ]);
}

#[cfg(test)]
mod tests;
