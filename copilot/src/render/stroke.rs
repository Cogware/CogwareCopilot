// SPDX-License-Identifier: GPL-3.0-only
//! A line that is dashed or curves through its points, and the line round a
//! filled shape.
//!
//! The plain polyline in [`super::plot`] turns at pixels and has a round end
//! on every piece. These want neither: a curve turned at whole pixels
//! wavers, and a dash with round ends is longer than it was asked to be. So
//! the path is laid out in fractions of a pixel in a buffer on the stack and
//! the dashes are measured off along it.

use crate::widget::Kind;
use crate::widget::drawn::Pen;
use crate::widget::outline::Outline;
use crate::{Color, Rect, Surface};

use super::corner::{curved, finished, held, root};
use super::cut::place;
use super::outline::fill_outline;

/// The most points a path is laid out with.
const MOST: usize = 256;

/// The most straight pieces one stretch of a curve is drawn with.
const PIECES: usize = 12;

/// A place on the screen, in pixels.
type Place = (f32, f32);

/// A path laid out in pixels.
struct Path {
    points: [Place; MOST],
    len: usize,
}

impl Path {
    /// The path through `vertex(0)` to `vertex(n - 1)`, back to the first
    /// when `closed` and curving through them when `smooth`, with `bend`
    /// keeping the curve where it may go. `None` for one with no length or with more points than there is room for.
    fn of(
        vertex: impl Fn(usize) -> Place,
        n: usize,
        closed: bool,
        smooth: bool,
        bend: impl Fn(Place) -> Place,
    ) -> Option<Self> {
        let closed = closed && n >= 3;
        if !(2..MOST).contains(&n) {
            return None;
        }
        let legs = if closed { n } else { n - 1 };
        let pieces = if smooth && n >= 3 {
            ((MOST - 1) / legs).clamp(1, PIECES)
        } else {
            1
        };
        let mut out = Self {
            points: [(0.0, 0.0); MOST],
            len: legs * pieces + 1,
        };
        for (k, slot) in out.points[..legs * pieces].iter_mut().enumerate() {
            let (leg, part) = (k / pieces, k % pieces);
            *slot = if part == 0 {
                vertex(leg)
            } else {
                bend(curved(&vertex, n, closed, leg, part as f32 / pieces as f32))
            };
        }
        out.points[legs * pieces] = vertex(legs % n);
        Some(out)
    }

    /// Carry both ends on by half a pixel.
    ///
    /// The path runs between the middles of pixels, and a dash is square:
    /// without this the first and the last would each be cut half way
    /// across one, and every dash of a level line would have soft ends.
    fn lengthen(&mut self) {
        let last = self.len - 1;
        for (end, next) in [(0, 1), (last, last - 1)] {
            let (a, b) = (self.points[end], self.points[next]);
            let (dx, dy) = (a.0 - b.0, a.1 - b.1);
            let length = root(dx * dx + dy * dy);
            if length > 0.0 {
                let half = 0.5 / length;
                self.points[end] = (a.0 + dx * half, a.1 + dy * half);
            }
        }
    }

    /// Each straight piece: where it starts and ends and how long it is.
    fn pieces(&self) -> impl Iterator<Item = (Place, Place, f32)> {
        self.points[..self.len].windows(2).map(|w| {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            (w[0], w[1], root(dx * dx + dy * dy))
        })
    }
}

/// What a line is drawn in: how thick, and its colour at either end.
#[derive(Clone, Copy)]
pub(super) struct Ink {
    /// Its thickness, in pixels.
    pub width: u32,
    /// The colour it starts in.
    pub from: Color,
    /// The colour it ends in.
    pub to: Color,
}

/// Draw the line through `vertex(0)` to `vertex(n - 1)`, given in pixels, as
/// `pen` says, curving no further than the box `at`. Returns `false`, with nothing drawn, for a path with too
/// many points to lay out.
#[allow(clippy::too_many_arguments)] // The path, its pen and its ink.
pub(super) fn stroke<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    vertex: impl Fn(usize) -> Place,
    n: usize,
    closed: bool,
    pen: Pen,
    ink: Ink,
    antialias: bool,
    at: Rect,
) -> bool {
    let bend = |(x, y): Place| {
        let (x, y) = held(at, (x - 0.5, y - 0.5));
        (x + 0.5, y + 0.5)
    };
    let Some(mut path) = Path::of(vertex, n, closed, pen.smooth, bend) else {
        return false;
    };
    let dashed = pen.dash > 0 && pen.gap > 0;
    if dashed && !(closed && n >= 3) {
        path.lengthen();
    }
    let width = ink.width.max(1) as f32;
    let total: f32 = path.pieces().map(|(_, _, l)| l).sum();
    // By the middle of what is being coloured, so neither end of the ramp
    // is missed by half a piece.
    let shade = |along: f32| {
        if ink.from == ink.to || total <= 0.0 {
            return ink.from;
        }
        let part = (along / total * 1024.0) as i32;
        super::gradient::mix(ink.from, ink.to, part, 1024)
    };
    let mut gone = 0.0;
    if !dashed {
        for (a, b, length) in path.pieces() {
            let color = shade(gone + length / 2.0);
            super::aa::line(surface, clip, a, b, width, color, antialias);
            gone += length;
        }
        return true;
    }
    let (dash, step) = (pen.dash as f32, (pen.dash + pen.gap) as f32);
    for (a, b, length) in path.pieces() {
        if length <= 0.0 {
            continue;
        }
        let along = |d: f32| {
            let t = d / length;
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        };
        // The dash this piece starts in, and each that starts within it.
        // Counted rather than added up, so a long line's last dash is as
        // true as its first.
        let mut k = (gone / step) as i32;
        while k as f32 * step < gone + length {
            let start = k as f32 * step;
            k += 1;
            let (from, to) = ((start - gone).max(0.0), (start + dash - gone).min(length));
            if to <= from {
                continue;
            }
            let color = shade(start + dash / 2.0);
            let (p, q) = (along(from), along(to));
            butt(surface, clip, p, q, width, color, antialias);
            // A dash bent round a corner has a notch in its outer side.
            if from == 0.0 && start < gone && width > 2.0 {
                super::aa::disc(surface, clip, p, width / 2.0, color, antialias);
            }
        }
        gone += length;
    }
    true
}

/// Fill the straight piece from `a` to `b`, `width` thick and square at
/// both ends.
fn butt<S: Surface + ?Sized>(
    surface: &mut S,
    clip: Rect,
    a: Place,
    b: Place,
    width: f32,
    color: Color,
    antialias: bool,
) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = root(dx * dx + dy * dy);
    if length <= 0.0 || color.is_transparent() {
        return;
    }
    let (ox, oy) = (-dy / length * width / 2.0, dx / length * width / 2.0);
    let corners = [
        (a.0 - ox, a.1 - oy),
        (b.0 - ox, b.1 - oy),
        (b.0 + ox, b.1 + oy),
        (a.0 + ox, a.1 + oy),
    ];
    fill_outline(surface, clip, |i| corners[i], 4, color, antialias);
}

/// Draw `kind` if it is a line or a shape that may have one round it,
/// returning whether it was: these overhang their box, and so must not be
/// culled by it.
pub(super) fn stroke_of_kind<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    at: Rect,
    clip: Rect,
    antialias: bool,
) -> bool {
    match kind {
        Kind::Line {
            points,
            width,
            color,
            color_to,
            closed,
            pen,
        } => {
            let ink = Ink {
                width: *width,
                from: *color,
                to: *color_to,
            };
            if *pen == Pen::default()
                || !penned(surface, at, clip, points, *closed, *pen, ink, antialias)
            {
                super::plot::polyline(
                    surface, at, clip, points, *width, *color, *color_to, *closed, antialias,
                );
            }
            true
        }
        // A polygon with no shape of its own draws nothing; only a block
        // falls back to its box.
        Kind::Polygon {
            outline,
            color,
            rim,
        } if !outline.is_box() => {
            super::plot::shape(surface, at, clip, outline, *color, antialias);
            if let Some(line) = rim.color {
                rimmed(surface, at, clip, outline, rim.width, line, antialias);
            }
            true
        }
        _ => false,
    }
}

/// Draw the line through `points` as `pen` says, returning whether it had
/// few enough of them to.
#[allow(clippy::too_many_arguments)] // The path, its pen and its ink.
fn penned<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    points: &[(f32, f32)],
    closed: bool,
    pen: Pen,
    ink: Ink,
    antialias: bool,
) -> bool {
    // Down the middle of the pixels a plain line's turns are on.
    let vertex = |i: usize| {
        let (x, y) = place(at, Some(points), true, i);
        (x + 0.5, y + 0.5)
    };
    let n = points.len();
    stroke(surface, clip, vertex, n, closed, pen, ink, antialias, at)
}

/// Draw the line round `kind` again, if it has one: over what it holds, as
/// the edge of a plate lies over what is printed on it.
pub(super) fn edge_over<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    at: Rect,
    clip: Rect,
    antialias: bool,
) {
    if let Kind::Polygon { outline, rim, .. } = kind
        && let Some(line) = rim.color
        && !outline.is_box()
    {
        rimmed(surface, at, clip, outline, rim.width, line, antialias);
    }
}

/// Draw a line `width` thick along the edge the fill of `outline` has.
fn rimmed<S: Surface + ?Sized>(
    surface: &mut S,
    at: Rect,
    clip: Rect,
    outline: &Outline,
    width: u32,
    color: Color,
    antialias: bool,
) {
    let vertex = |i: usize| place(at, Some(&outline.points), antialias, i);
    let n = outline.points.len();
    let (pen, from) = (Pen::default(), color);
    let ink = Ink {
        width,
        from,
        to: color,
    };
    match finished(vertex, n, outline, at) {
        Some(round) => {
            let turn = |i: usize| round.at(i);
            stroke(
                surface,
                clip,
                turn,
                round.len(),
                true,
                pen,
                ink,
                antialias,
                at,
            )
        }
        None => stroke(surface, clip, vertex, n, true, pen, ink, antialias, at),
    };
}

#[cfg(test)]
mod tests;
