// SPDX-License-Identifier: GPL-3.0-only
//! The two long sides of a bank cut to curves of their own.
//!
//! A `profile` steps each cell to a flat end. An edge is a line the cells'
//! ends lie along, so a bank can follow the outline printed round it: both
//! ends of a level bar cut on the slant, or the tops and bottoms of a row
//! of columns each following a different curve.

use alloc::vec::Vec;

use crate::widget::sweep::root;

/// The most corners of its edges one cell is cut to between its two sides.
/// An edge with more than this inside one cell is a curve drawn finer than
/// the cell shows, and the rest are cut straight across.
pub const KNOTS: usize = 6;

/// The curves a bank's cells are cut to, as points in its box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edges {
    /// The side the cells stand on, each point `(x, y)` in 0.0..=1.0 from
    /// the box's top-left. Fewer than two is the box's own edge: the bottom
    /// of a bank running rightwards, the left of one stacking upwards.
    pub near: Vec<(f32, f32)>,
    /// The side the cells reach towards, given the same way. Fewer than two
    /// points is the box's far edge.
    pub far: Vec<(f32, f32)>,
}

impl Edges {
    /// Whether neither side has a curve, which is a plain bank.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.near.len() < 2 && self.far.len() < 2
    }

    /// How far across the box the two sides stand at `along`, all three as
    /// fractions measured from the bank's origin corner. The far side is
    /// never short of the near one.
    #[must_use]
    pub fn at(&self, vertical: bool, along: f32) -> (f32, f32) {
        let near = sample(&self.near, vertical, along).unwrap_or(0.0);
        let far = sample(&self.far, vertical, along).unwrap_or(1.0);
        (near, far.max(near))
    }

    /// Where either side has a corner strictly between `from` and `to`
    /// along the bank, as fractions in rising order written into `out`.
    /// Returns how many there are.
    #[must_use]
    pub fn knots(&self, vertical: bool, from: f32, to: f32, out: &mut [f32; KNOTS]) -> usize {
        let mut count = 0;
        for &p in self.near.iter().chain(&self.far) {
            let along = placed(p, vertical).0;
            // Written this way round so a corner that is not a number is
            // left out rather than sorted.
            let inside = along > from && along < to;
            if !inside || out[..count].contains(&along) || count == KNOTS {
                continue;
            }
            // Slid down into its place among the ones already found.
            let mut at = count;
            while at > 0 && out[at - 1] > along {
                out[at] = out[at - 1];
                at -= 1;
            }
            out[at] = along;
            count += 1;
        }
        count
    }

    /// How far across a box `span` long and `across` deep, in pixels, a
    /// line `gap` pixels clear of one side stands `along` pixels from the
    /// bank's origin: past the far side when `far`, short of the near one
    /// otherwise.
    ///
    /// The gap is measured square to the side, so beside a slope the line
    /// stands further off across the box than beside a level run, and it
    /// rounds a corner that points at it.
    #[must_use]
    pub fn clear(
        &self,
        vertical: bool,
        far: bool,
        along: f32,
        (span, across): (f32, f32),
        gap: f32,
    ) -> f32 {
        let (near_at, far_at) = self.at(vertical, if span > 0.0 { along / span } else { 0.0 });
        let (points, out) = if far {
            (&self.far, 1.0)
        } else {
            (&self.near, -1.0)
        };
        // Straight across from the side is the least the line can stand
        // off, and all there is to it where the side holds its end's value.
        let mut best = if far { far_at } else { near_at } * across + out * gap;
        if points.len() < 2 || gap <= 0.0 || gap.is_nan() {
            return best;
        }
        let mut reach = |candidate: f32| {
            best = if far {
                best.max(candidate)
            } else {
                best.min(candidate)
            };
        };
        let pixel = |p: (f32, f32)| {
            let (a, r) = placed(p, vertical);
            (a * span, clamp01(r) * across)
        };
        for pair in points.windows(2) {
            let (a, b) = (pixel(pair[0]), pixel(pair[1]));
            let (p, q) = if a.0 <= b.0 { (a, b) } else { (b, a) };
            // Round each corner, which is all that keeps the gap where two
            // runs meet in a point.
            for end in [p, q] {
                let off = along - end.0;
                if off.abs() <= gap {
                    reach(end.1 + out * root(gap * gap - off * off));
                }
            }
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let len = root(dx * dx + dy * dy);
            if len <= 0.0 {
                continue;
            }
            // The run moved `gap` square to itself, towards the outside.
            let (nx, ny) = (-out * dy / len * gap, out * dx / len * gap);
            let (from, to) = (p.0 + nx, q.0 + nx);
            if to > from && along >= from && along <= to {
                reach(p.1 + ny + dy * (along - from) / (to - from));
            }
        }
        best
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// A point of the box as how far along the bank and how far across it. A
/// bank is read from its bottom-left corner, and the box from its top-left.
fn placed(p: (f32, f32), vertical: bool) -> (f32, f32) {
    if vertical {
        (1.0 - p.1, p.0)
    } else {
        (p.0, 1.0 - p.1)
    }
}

/// Where the line through `points` stands at `along`, or `None` for a line
/// of fewer than two points. Past either end it holds the end's value.
fn sample(points: &[(f32, f32)], vertical: bool, along: f32) -> Option<f32> {
    if points.len() < 2 {
        return None;
    }
    let mut nearest = (f32::MAX, 0.0);
    for pair in points.windows(2) {
        let (a, b) = (placed(pair[0], vertical), placed(pair[1], vertical));
        let (lo, hi) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        if along >= lo.0 && along <= hi.0 {
            let run = hi.0 - lo.0;
            let t = if run > 0.0 { (along - lo.0) / run } else { 0.0 };
            return Some(clamp01(lo.1 + (hi.1 - lo.1) * t));
        }
        for end in [lo, hi] {
            let away = (along - end.0).abs();
            if away < nearest.0 {
                nearest = (away, end.1);
            }
        }
    }
    Some(clamp01(nearest.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_with_no_curves_reaches_from_edge_to_edge() {
        let plain = Edges::default();
        assert!(plain.is_empty());
        assert_eq!(plain.at(false, 0.3), (0.0, 1.0));
    }

    #[test]
    fn a_rightward_bank_measures_its_edges_up_from_the_bottom() {
        let edges = Edges {
            near: alloc::vec![(0.0, 1.0), (1.0, 0.5)],
            far: alloc::vec![(0.0, 0.5), (1.0, 0.0)],
        };
        assert_eq!(edges.at(false, 0.0), (0.0, 0.5));
        assert_eq!(edges.at(false, 0.5), (0.25, 0.75));
        assert_eq!(edges.at(false, 1.0), (0.5, 1.0));
    }

    #[test]
    fn an_upward_bank_measures_its_edges_from_the_left_and_counts_from_the_bottom() {
        let edges = Edges {
            near: alloc::vec![(0.0, 1.0), (0.4, 0.0)],
            far: Vec::new(),
        };
        assert_eq!(edges.at(true, 0.0), (0.0, 1.0));
        assert_eq!(edges.at(true, 1.0), (0.4, 1.0));
    }

    #[test]
    fn an_edge_holds_its_end_past_the_last_point_and_never_crosses_the_other() {
        let edges = Edges {
            near: alloc::vec![(0.2, 0.2), (0.6, 0.2)],
            far: alloc::vec![(0.0, 0.9), (1.0, 0.9)],
        };
        // The near side is above the far one here, so the cell is empty
        // rather than inside out.
        assert_eq!(edges.at(false, 0.0), (0.8, 0.8));
        assert_eq!(edges.at(false, 1.0), (0.8, 0.8));
    }

    #[test]
    fn the_corners_inside_a_cell_are_found_in_order_and_once() {
        let edges = Edges {
            near: alloc::vec![(0.0, 1.0), (0.5, 0.8), (0.3, 0.9), (1.0, 1.0)],
            far: alloc::vec![(0.0, 0.0), (0.5, 0.2), (0.45, f32::NAN), (1.0, 0.0)],
        };
        let mut out = [0.0; KNOTS];
        let n = edges.knots(false, 0.2, 0.6, &mut out);
        assert_eq!(&out[..n], [0.3, 0.45, 0.5]);
        // The ends of the cell are not corners inside it.
        assert_eq!(edges.knots(false, 0.3, 0.5, &mut out), 1);
        assert_eq!(edges.knots(false, 0.6, 0.9, &mut out), 0);
        // An upward bank counts along from the bottom of the box.
        let up = Edges {
            near: alloc::vec![(0.0, 1.0), (0.2, 0.25), (0.0, 0.0)],
            far: Vec::new(),
        };
        let n = up.knots(true, 0.5, 1.0, &mut out);
        assert_eq!(&out[..n], [0.75]);
    }

    #[test]
    fn more_corners_than_a_cell_can_hold_are_left_out_and_not_overrun() {
        let edges = Edges {
            near: (0..40).map(|i| (i as f32 / 40.0, 0.5)).collect(),
            far: Vec::new(),
        };
        let mut out = [0.0; KNOTS];
        assert_eq!(edges.knots(false, 0.0, 1.0, &mut out), KNOTS);
        assert!(out.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_gap_beside_a_slope_is_measured_square_to_it() {
        // The far side climbs three across for every four along.
        let edges = Edges {
            near: Vec::new(),
            far: alloc::vec![(0.0, 1.0), (1.0, 0.25)],
        };
        let size = (100.0, 100.0);
        // Ten pixels square to a 3-4-5 slope is 12.5 straight across.
        let stood = edges.clear(false, true, 50.0, size, 10.0);
        assert!((stood - (37.5 + 12.5)).abs() < 0.05, "{stood}");
        // The near side is the box's own level edge.
        assert_eq!(edges.clear(false, false, 50.0, size, 10.0), -10.0);
        assert_eq!(edges.clear(false, true, 50.0, size, 0.0), 37.5);
    }

    #[test]
    fn a_gap_rounds_a_peak_and_fills_a_valley_without_a_step() {
        let peak = Edges {
            near: Vec::new(),
            far: alloc::vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)],
        };
        let size = (100.0, 100.0);
        // Over the point itself the line is the gap away, not the gap
        // divided by the slope's cosine.
        assert!((peak.clear(false, true, 50.0, size, 10.0) - 110.0).abs() < 0.05);
        let mut last = peak.clear(false, true, 0.0, size, 10.0);
        for x in 1..=100 {
            let here = peak.clear(false, true, x as f32, size, 10.0);
            assert!(
                (here - last).abs() < 3.5,
                "a step of {} at {x}",
                here - last
            );
            last = here;
        }
        let valley = Edges {
            near: Vec::new(),
            far: alloc::vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)],
        };
        // In the valley both slopes are the gap away, which is further up
        // than the gap straight above the foot.
        assert!(valley.clear(false, true, 50.0, size, 10.0) > 20.0);
    }

    #[test]
    fn a_gap_from_the_near_side_is_measured_the_other_way() {
        let edges = Edges {
            near: alloc::vec![(0.0, 1.0), (1.0, 0.25)],
            far: Vec::new(),
        };
        let stood = edges.clear(false, false, 50.0, (100.0, 100.0), 10.0);
        assert!((stood - (37.5 - 12.5)).abs() < 0.05, "{stood}");
        let nonsense = edges.clear(false, false, f32::NAN, (0.0, 0.0), f32::NAN);
        assert!(!nonsense.is_infinite());
    }

    #[test]
    fn a_point_that_is_not_a_number_reads_as_the_box_edge() {
        let edges = Edges {
            near: alloc::vec![(0.0, f32::NAN), (1.0, f32::NAN)],
            far: Vec::new(),
        };
        assert_eq!(edges.at(false, 0.5), (0.0, 1.0));
    }
}
