// SPDX-License-Identifier: GPL-3.0-only
//! A bargraph laid along a path: cells that climb a diagonal, turn a corner
//! or follow a curve, lighting in order as the reading rises.
//!
//! The geometry is here rather than in the renderer because the damage
//! tracker needs the same cells: which ones a change of reading relights.

use alloc::vec::Vec;

use super::{Accent, Zone, lit_segments};
use crate::{Color, Rect};

/// The most cells a sweep is cut into.
pub const MAX_CELLS: u32 = 256;

/// A bargraph along a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    /// The path the cells follow, each point `(x, y)` in 0.0..=1.0 from the
    /// box's top-left. Fewer than two is nothing to follow.
    pub points: Vec<(f32, f32)>,
    /// How far along the path the reading has got, 0.0 to 1.0.
    pub value: f32,
    /// How many cells.
    pub segments: u32,
    /// Pixels of dark between cells, measured along the path.
    pub gap: u32,
    /// How wide the band of cells is, in pixels.
    pub thickness: u32,
    /// Whether the cells are cut straight up and down rather than square
    /// across the path, as the bars of a display behind a slanted mask are.
    pub upright: bool,
    /// A lit cell outside every band.
    pub fill: Color,
    /// A cell that is not lit. Transparent leaves it unpainted.
    pub track: Color,
    /// Bands along the path, each colouring the cells from where it starts.
    pub zones: Vec<Zone>,
    /// A second colour on every Nth cell, or `None` for none.
    pub accent: Option<Accent>,
}

/// The square root of `v`, to well within a pixel over any length a scene
/// can hold. `core` has none for floats.
pub(crate) fn root(v: f32) -> f32 {
    if v.is_nan() || v <= 0.0 {
        return 0.0;
    }
    let mut x = (crate::trig::isqrt(v as i32).max(1)) as f32;
    for _ in 0..3 {
        x = 0.5 * (x + v / x);
    }
    x
}

impl Sweep {
    /// How many cells there are, and how many of them the reading lights.
    #[must_use]
    pub fn cells(&self) -> (u32, u32) {
        let n = self.segments.min(MAX_CELLS);
        let value = if self.value.is_nan() { 0.0 } else { self.value };
        (n, lit_segments(value.clamp(0.0, 1.0), n).min(n))
    }

    /// Point `i` of the path in pixels. The path is drawn half a band in
    /// from each edge of `at`, so a band along an edge stays inside the box.
    fn vertex(&self, at: Rect, i: usize) -> (f32, f32) {
        let inset = self.thickness as f32 / 2.0;
        let span = |size: u32| (size as f32 - self.thickness as f32).max(0.0);
        let unit = |f: f32| if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
        let (fx, fy) = self.points[i];
        (
            at.left() as f32 + inset + unit(fx) * span(at.size.w),
            at.top() as f32 + inset + unit(fy) * span(at.size.h),
        )
    }

    /// The path's length in pixels, in a box at `at`.
    #[must_use]
    pub fn length(&self, at: Rect) -> f32 {
        (1..self.points.len()).map(|i| self.leg(at, i)).sum()
    }

    /// The length in pixels of the straight run that ends at point `i` of
    /// the path, or nothing when there is no such run.
    #[must_use]
    pub fn leg(&self, at: Rect, i: usize) -> f32 {
        if i == 0 || i >= self.points.len() {
            return 0.0;
        }
        let (a, b) = (self.vertex(at, i - 1), self.vertex(at, i));
        root((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1))
    }

    /// Where `along` pixels of the path is in a box at `at`, and half the
    /// band's width as a vector across it there.
    #[must_use]
    pub fn across(&self, at: Rect, along: f32) -> ((f32, f32), (f32, f32)) {
        let half = self.thickness as f32 / 2.0;
        let mut left = along;
        let mut found = (self.vertex(at, 0), (0.0, half));
        for i in 1..self.points.len() {
            let (a, b) = (self.vertex(at, i - 1), self.vertex(at, i));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = root(dx * dx + dy * dy);
            if len <= 0.0 {
                continue;
            }
            let t = (left / len).clamp(0.0, 1.0);
            let offset = if self.upright {
                (0.0, half)
            } else {
                (-dy / len * half, dx / len * half)
            };
            found = ((a.0 + dx * t, a.1 + dy * t), offset);
            if left <= len {
                break;
            }
            left -= len;
        }
        found
    }

    /// The four corners of cell `i` in a box at `at`, in pixels, or `None`
    /// if there is no such cell or no path to put it on.
    #[must_use]
    pub fn cell(&self, at: Rect, i: u32) -> Option<[(f32, f32); 4]> {
        let (n, _) = self.cells();
        if i >= n || self.points.len() < 2 || self.thickness == 0 {
            return None;
        }
        let pitch = self.length(at) / n as f32;
        // Never so much dark that a cell vanishes.
        let gap = (self.gap as f32).min(pitch * 0.75);
        let (from, to) = (
            i as f32 * pitch + gap / 2.0,
            (i + 1) as f32 * pitch - gap / 2.0,
        );
        if to <= from {
            return None;
        }
        let ((ax, ay), (aox, aoy)) = self.across(at, from);
        let ((bx, by), (box_, boy)) = self.across(at, to);
        Some([
            (ax - aox, ay - aoy),
            (bx - box_, by - boy),
            (bx + box_, by + boy),
            (ax + aox, ay + aoy),
        ])
    }

    /// The rectangle holding every cell from `first` up to but not including
    /// `end`, grown a pixel for their soft edges.
    #[must_use]
    pub fn bounds(&self, at: Rect, first: u32, end: u32) -> Option<Rect> {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for corner in (first..end).filter_map(|i| self.cell(at, i)).flatten() {
            x0 = x0.min(corner.0);
            y0 = y0.min(corner.1);
            x1 = x1.max(corner.0);
            y1 = y1.max(corner.1);
        }
        if x1 < x0 || y1 < y0 {
            return None;
        }
        let (left, top) = (x0 as i32 - 2, y0 as i32 - 2);
        Some(Rect::new(
            left,
            top,
            (x1 as i32 + 3 - left).max(0) as u32,
            (y1 as i32 + 3 - top).max(0) as u32,
        ))
    }

    /// The rectangle that can differ when the reading moves from `old` to
    /// `new`: the cells whose state changed, or `None` if none did.
    #[must_use]
    pub fn damage(&self, at: Rect, old: f32, new: f32) -> Option<Rect> {
        let lit = |value: f32| {
            Self {
                value,
                ..self.without_lists()
            }
            .cells()
            .1
        };
        let (a, b) = (lit(old), lit(new));
        self.bounds(at, a.min(b), a.max(b))
    }

    /// This sweep's numbers without its path or bands, which costs nothing to
    /// make and is all that counting lit cells needs.
    fn without_lists(&self) -> Self {
        Self {
            points: Vec::new(),
            zones: Vec::new(),
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn ramp() -> Sweep {
        Sweep {
            points: vec![(0.0, 1.0), (0.5, 0.0), (1.0, 0.0)],
            value: 0.5,
            segments: 10,
            gap: 2,
            thickness: 10,
            upright: true,
            fill: Color::WHITE,
            track: Color::BLACK,
            zones: Vec::new(),
            accent: None,
        }
    }

    const AT: Rect = Rect::new(100, 50, 210, 110);

    #[test]
    fn cells_are_laid_end_to_end_along_the_whole_path() {
        let s = ramp();
        let first = s.cell(AT, 0).unwrap();
        let last = s.cell(AT, 9).unwrap();
        // Half a band in from the box, half a gap in from the path's end.
        assert!((first[0].0 - 105.5).abs() < 1.0, "{first:?}");
        assert!((last[1].0 - 304.0).abs() < 1.5, "{last:?}");
        // The first climbs and the last runs level along the top.
        assert!(first[1].1 < first[0].1);
        assert!((last[0].1 - last[1].1).abs() < 0.01);
        assert_eq!(s.cell(AT, 10), None);
    }

    #[test]
    fn an_upright_cell_is_cut_vertically_and_a_square_one_across_the_path() {
        let upright = ramp().cell(AT, 1).unwrap();
        assert!((upright[0].0 - upright[3].0).abs() < 0.01);
        assert!((upright[3].1 - upright[0].1 - 10.0).abs() < 0.01);
        let square = Sweep {
            upright: false,
            ..ramp()
        };
        let c = square.cell(AT, 1).unwrap();
        assert!((c[0].0 - c[3].0).abs() > 1.0, "{c:?}");
    }

    #[test]
    fn every_cell_stays_inside_the_box() {
        for upright in [true, false] {
            let s = Sweep { upright, ..ramp() };
            let all = s.bounds(AT, 0, 10).unwrap();
            // The soft-edge pixel either side is the only overhang.
            assert!(AT.inset(-3).contains_rect(all), "{all:?}");
        }
    }

    #[test]
    fn a_reading_lights_whole_cells_and_damage_names_only_the_ones_that_changed() {
        let s = ramp();
        assert_eq!(s.cells(), (10, 5));
        assert_eq!(s.damage(AT, 0.5, 0.5), None);
        assert_eq!(s.damage(AT, 0.41, 0.49), None, "the same cell");
        let moved = s.damage(AT, 0.5, 0.7).unwrap();
        assert!(moved.contains_rect(s.bounds(AT, 5, 7).unwrap()));
        assert!(!moved.intersects(s.bounds(AT, 0, 3).unwrap()));
    }

    #[test]
    fn nonsense_has_no_cells() {
        let none = Sweep {
            points: vec![(0.5, 0.5)],
            ..ramp()
        };
        assert_eq!(none.cell(AT, 0), None);
        let flat = Sweep {
            points: vec![(0.3, 0.3), (0.3, 0.3), (f32::NAN, 0.2)],
            thickness: 0,
            ..ramp()
        };
        assert_eq!(flat.bounds(AT, 0, 10), None);
        let wild = Sweep {
            segments: u32::MAX,
            value: f32::NAN,
            gap: u32::MAX,
            ..ramp()
        };
        assert_eq!(wild.cells(), (MAX_CELLS, 0));
        assert!(wild.cell(AT, 3).is_some());
    }
}
