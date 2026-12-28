// SPDX-License-Identifier: GPL-3.0-only
//! A surface that keeps what is drawn through it inside an outline.
//!
//! Like the leaning surface, this knows nothing of what is being drawn: a
//! widget's children are painted by the code that always paints them, and
//! each row they emit is cut down to the spans of it the outline holds. A
//! pixel is inside when its centre is, the rule an outline's own fill uses
//! with antialiasing off, so what is cut never reaches past the piece it is
//! cut to.

use crate::surface::Caps;
use crate::widget::Kind;
use crate::widget::outline::Outline;
use crate::{Color, PixelFormat, Rect, Size, Surface};

use super::corner::{Rounded, finished};
use super::outline::{MAX_CROSSINGS, crossings};

/// The outline a widget of `kind` cuts its children to: its own where it
/// has one, and otherwise its box.
fn outline_of(kind: &Kind) -> Option<&Outline> {
    match kind {
        Kind::RoundRect { outline, .. } | Kind::Polygon { outline, .. } => Some(outline),
        Kind::Metal(metal) => Some(&metal.outline),
        Kind::Led { print, .. } => Some(&print.shape),
        _ => None,
    }
}

/// Corner `i` of an outline in pixels: of `points` laid out in `at` the way
/// their fill lays them out, or of the box itself.
pub(super) fn place(at: Rect, points: Option<&[(f32, f32)]>, smooth: bool, i: usize) -> (f32, f32) {
    let Some(points) = points else {
        return super::plot::box_corners(at)[i % 4];
    };
    let unit = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    let w = (at.size.w as i32 - 1).max(0) as f32;
    let h = (at.size.h as i32 - 1).max(0) as f32;
    let (fx, fy) = points[i % points.len()];
    let (x, y) = (unit(fx) * w, unit(fy) * h);
    // An aliased fill puts its corners on whole pixels.
    let (x, y) = if smooth {
        (x, y)
    } else {
        ((x as i32) as f32, (y as i32) as f32)
    };
    (at.left() as f32 + x, at.top() as f32 + y)
}

/// What rows are cut to.
// On the stack for the length of one paint; a box would be an allocation
// in a frame.
#[allow(clippy::large_enum_variant)]
enum Shape<'a> {
    /// A plain rectangle, which needs no arithmetic a row.
    Box,
    /// A box with one radius at every corner, which its own fill draws from
    /// a circle and not from an outline.
    Radius(i32),
    /// An outline's own points, as fractions of the box.
    Points(&'a [(f32, f32)]),
    /// An outline with its corners cut, in pixels.
    Round(Rounded),
}

/// A surface that passes on only what falls inside an outline.
pub(super) struct Cut<'s, 'a, S: Surface + ?Sized> {
    inner: &'s mut S,
    /// The box the outline is laid out in, which nothing is drawn outside.
    at: Rect,
    shape: Shape<'a>,
    /// Whether the outline's points are placed as its antialiased fill
    /// places them, so the cut follows the edge that was drawn.
    smooth: bool,
    /// The row the crossings below were worked out for.
    row: i32,
    /// Where the outline crosses that row, in pairs that bound what is
    /// inside.
    xs: [f32; MAX_CROSSINGS],
    count: usize,
}

impl<'s, 'a, S: Surface + ?Sized> Cut<'s, 'a, S> {
    /// A surface cutting what is drawn to the outline of `kind` in `at`.
    pub(super) fn new(inner: &'s mut S, kind: &'a Kind, at: Rect, smooth: bool) -> Self {
        let frame = match kind {
            Kind::Frame { radius, .. } => Some(Outline::boxed(*radius)),
            _ => None,
        };
        let outline = outline_of(kind);
        let points = outline.filter(|o| !o.is_box()).map(|o| &o.points[..]);
        let n = points.map_or(4, <[_]>::len);
        let vertex = |i: usize| place(at, points, smooth, i);
        // One radius all round a box, as its fill limits it.
        let even = match (outline, &frame) {
            (Some(o), _) if o.is_box() && o.corners.is_empty() => Some(o.radius),
            (None, Some(f)) => Some(f.radius),
            _ => None,
        }
        .map(|r| r.min(at.size.w / 2).min(at.size.h / 2) as i32);
        let shape = match (even, points) {
            (Some(0), _) => Shape::Box,
            (Some(r), _) => Shape::Radius(r),
            (None, points) => match (outline.and_then(|o| finished(vertex, n, o, at)), points) {
                (Some(round), _) => Shape::Round(round),
                (None, Some(points)) => Shape::Points(points),
                (None, None) => Shape::Box,
            },
        };
        Self {
            inner,
            at,
            shape,
            smooth,
            row: i32::MIN,
            xs: [0.0; MAX_CROSSINGS],
            count: 0,
        }
    }

    /// Work out where the outline crosses row `y`, unless that is the row
    /// already held.
    fn seek(&mut self, y: i32) {
        if y == self.row {
            return;
        }
        self.row = y;
        let yc = y as f32 + 0.5;
        self.count = match &self.shape {
            Shape::Box | Shape::Radius(_) => 0,
            Shape::Points(points) => {
                let (at, smooth) = (self.at, self.smooth);
                let vertex = |i: usize| place(at, Some(points), smooth, i);
                crossings(vertex, points.len(), yc, &mut self.xs)
            }
            Shape::Round(round) => crossings(|i| round.at(i), round.len(), yc, &mut self.xs),
        };
    }

    /// Call `emit` with each stretch of `x..x + count` on row `y` that is
    /// inside the outline, as where it starts and how far along the run
    /// that is.
    fn spans(
        &mut self,
        x: i32,
        y: i32,
        count: usize,
        mut emit: impl FnMut(&mut S, i32, usize, usize),
    ) {
        if y < self.at.top() || y >= self.at.bottom() || count == 0 {
            return;
        }
        let (from, to) = (i64::from(x), i64::from(x) + count as i64);
        let mut piece = |inner: &mut S, a: i64, b: i64| {
            let (a, b) = (a.max(from), b.min(to));
            if b > a {
                emit(inner, a as i32, (a - from) as usize, (b - a) as usize);
            }
        };
        let inset = match self.shape {
            Shape::Box => Some(0),
            Shape::Radius(r) => Some(super::draw::round_rect::corner_inset(
                r,
                self.at.size.h as i32,
                y - self.at.top(),
            )),
            _ => None,
        };
        if let Some(inset) = inset {
            let (l, r) = (i64::from(self.at.left()), i64::from(self.at.right()));
            return piece(self.inner, l + i64::from(inset), r - i64::from(inset));
        }
        self.seek(y);
        for pair in self.xs[..self.count].as_chunks::<2>().0 {
            // The first column whose centre is at or past the crossing, up
            // to the first whose centre is past the far one.
            let a = super::aa::ceil_i(pair[0] - 0.5);
            let b = super::aa::ceil_i(pair[1] - 0.5);
            piece(self.inner, i64::from(a), i64::from(b));
        }
    }
}

impl<S: Surface + ?Sized> Surface for Cut<'_, '_, S> {
    fn size(&self) -> Size {
        self.inner.size()
    }

    fn format(&self) -> PixelFormat {
        self.inner.format()
    }

    // Whether a blend reaches the glass is the surface's own business, and
    // a haze drawn through this one asks.
    fn caps(&self) -> Caps {
        if self.inner.caps().contains(Caps::READ_BACK) {
            Caps::READ_BACK
        } else {
            Caps::NONE
        }
    }

    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.spans(x, y, count as usize, |inner, at, _, len| {
            inner.fill_span(at, y, len as u32, color);
        });
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.spans(x, y, src.len(), |inner, at, skip, len| {
            inner.blit_span(at, y, &src[skip..skip + len]);
        });
    }

    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.spans(x, y, src.len(), |inner, at, skip, len| {
            inner.blend_span(at, y, &src[skip..skip + len]);
        });
    }

    fn blend_run(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.spans(x, y, count as usize, |inner, at, _, len| {
            inner.blend_run(at, y, len as u32, color);
        });
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

#[cfg(test)]
mod tests;
