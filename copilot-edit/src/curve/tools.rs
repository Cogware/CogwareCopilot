// SPDX-License-Identifier: GPL-3.0-only
//! Sketch tools that work on several points at once or by typed dimensions:
//! moving a group, lining points up, an edge by its length and angle, and a
//! notch cut into an edge.

use copilot::widget::outline::Corner;

use super::sketch::Point;

/// `points` with each of `which` moved by `by`, the group stopping together
/// at the edge of the box so its shape is kept.
pub(super) fn shifted(points: &[Point], which: &[usize], by: Point) -> Vec<Point> {
    let held = |by: f32, pick: fn(&Point) -> f32| {
        which
            .iter()
            .filter_map(|&i| points.get(i))
            .fold(by, |by, p| by.clamp(-pick(p), 1.0 - pick(p)))
    };
    let by = (held(by.0, |p| p.0), held(by.1, |p| p.1));
    let mut out = points.to_vec();
    for &i in which {
        if let Some(p) = out.get_mut(i) {
            *p = (p.0 + by.0, p.1 + by.1);
        }
    }
    out
}

/// `points` with each of `which` brought level with point `to`, or with
/// `upright` put directly above or below it.
pub(super) fn aligned(points: &[Point], which: &[usize], to: usize, upright: bool) -> Vec<Point> {
    let mut out = points.to_vec();
    let Some(&target) = points.get(to) else {
        return out;
    };
    for &i in which {
        if let Some(p) = out.get_mut(i) {
            if upright {
                p.0 = target.0;
            } else {
                p.1 = target.1;
            }
        }
    }
    out
}

/// The edge from `from` to `to` as a length in pixels and an angle in
/// degrees, measured anticlockwise from pointing right as a drawing does.
pub(super) fn polar(from: Point, to: Point, span: Point) -> (f32, f32) {
    let (dx, dy) = ((to.0 - from.0) * span.0, (to.1 - from.1) * span.1);
    let angle = (-dy).atan2(dx).to_degrees();
    (
        dx.hypot(dy),
        if angle < 0.0 { angle + 360.0 } else { angle },
    )
}

/// Where an edge of `length` pixels at `angle` degrees from `from` ends,
/// held inside the box.
pub(super) fn from_polar(from: Point, length: f32, angle: f32, span: Point) -> Point {
    let (sin, cos) = angle.to_radians().sin_cos();
    (
        (from.0 + length * cos / span.0.max(1.0)).clamp(0.0, 1.0),
        (from.1 - length * sin / span.1.max(1.0)).clamp(0.0, 1.0),
    )
}

/// The edge of the shape nearest `at`, as the index of the point it starts
/// from, when one is within `reach`. All in screen points.
pub(super) fn edge_near(line: &[Point], closed: bool, at: Point, reach: f32) -> Option<usize> {
    let n = line.len();
    if n < 2 {
        return None;
    }
    let distance = |i: usize| {
        let (a, b) = (line[i], line[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let along = dx * dx + dy * dy;
        let t = if along > 0.0 {
            (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / along).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a.0 + dx * t - at.0).hypot(a.1 + dy * t - at.1)
    };
    (0..if closed { n } else { n - 1 })
        .map(|i| (i, distance(i)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// A notch's three dimensions, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Notch {
    /// How wide the opening is along the edge.
    pub width: f32,
    /// How far it goes into the shape. Negative raises a tab instead.
    pub depth: f32,
    /// How far each side leans in before reaching the floor.
    pub taper: f32,
}

impl Default for Notch {
    fn default() -> Self {
        Self {
            width: 120.0,
            depth: 20.0,
            taper: 10.0,
        }
    }
}

/// The outline with a notch cut into the middle of the edge that starts at
/// point `edge`, or `None` when it does not fit the edge or the box.
pub(super) fn notched(
    points: &[Point],
    corners: &[Corner],
    edge: usize,
    notch: Notch,
    span: Point,
    usual: Corner,
) -> Option<(Vec<Point>, Vec<Corner>)> {
    let n = points.len();
    if n < 3 || edge >= n {
        return None;
    }
    let px = |p: Point| (p.0 * span.0, p.1 * span.1);
    let (a, b) = (px(points[edge]), px(points[(edge + 1) % n]));
    let length = (b.0 - a.0).hypot(b.1 - a.1);
    let taper = notch.taper.clamp(0.0, notch.width / 2.0);
    if notch.width <= 0.0 || notch.depth == 0.0 || notch.width >= length {
        return None;
    }
    let along = ((b.0 - a.0) / length, (b.1 - a.1) / length);
    // Twice the signed area: its sign says which way round the points run,
    // and so which side of the edge is the inside.
    let area: f32 = (0..n)
        .map(|i| {
            let (p, q) = (px(points[i]), px(points[(i + 1) % n]));
            p.0 * q.1 - q.0 * p.1
        })
        .sum();
    let side = if area < 0.0 { -1.0 } else { 1.0 };
    let inward = (-along.1 * side, along.0 * side);
    let at = |s: f32, d: f32| {
        (
            (a.0 + along.0 * s + inward.0 * d) / span.0.max(1.0),
            (a.1 + along.1 * s + inward.1 * d) / span.1.max(1.0),
        )
    };
    let (start, end) = ((length - notch.width) / 2.0, (length + notch.width) / 2.0);
    let mut cut = vec![at(start, 0.0), at(start + taper, notch.depth)];
    // Sides that meet leave a V with one point at the bottom.
    if end - taper - (start + taper) > 0.5 {
        cut.push(at(end - taper, notch.depth));
    }
    cut.push(at(end, 0.0));
    let inside = |p: &Point| (-0.0005..=1.0005).contains(&p.0) && (-0.0005..=1.0005).contains(&p.1);
    if !cut.iter().all(inside) {
        return None;
    }
    let mut out = points.to_vec();
    let mut cuts: Vec<Corner> = (0..n)
        .map(|i| corners.get(i).copied().unwrap_or(usual))
        .collect();
    for (k, p) in cut.iter().enumerate() {
        out.insert(edge + 1 + k, (p.0.clamp(0.0, 1.0), p.1.clamp(0.0, 1.0)));
        cuts.insert(edge + 1 + k, usual);
    }
    Some((out, cuts))
}

impl super::CurveEdit {
    /// Every selected handle, the one last clicked first.
    pub(super) fn chosen(&self) -> Vec<usize> {
        let Some(first) = self.picked else {
            return Vec::new();
        };
        let mut out = vec![first];
        for &i in &self.also {
            if !out.contains(&i) {
                out.push(i);
            }
        }
        out
    }

    /// Select `i` alone, or nothing.
    pub(super) fn pick(&mut self, i: Option<usize>) {
        self.picked = i;
        self.also.clear();
    }

    /// Add `i` to the selection, or take it out if it is in.
    pub(super) fn toggle(&mut self, i: usize) {
        if self.picked == Some(i) {
            self.picked = (!self.also.is_empty()).then(|| self.also.remove(0));
        } else if let Some(at) = self.also.iter().position(|&o| o == i) {
            self.also.remove(at);
        } else if self.picked.is_none() {
            self.picked = Some(i);
        } else {
            self.also.push(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: [Point; 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    const SPAN: Point = (400.0, 100.0);

    fn near(a: Point, b: Point) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    #[test]
    fn a_notch_is_centred_goes_inwards_and_leans_by_its_taper() {
        let notch = Notch {
            width: 100.0,
            depth: 20.0,
            taper: 10.0,
        };
        let (pts, cuts) = notched(&BOX, &[], 0, notch, SPAN, Corner::Sharp).unwrap();
        assert_eq!((pts.len(), cuts.len()), (8, 8));
        for (got, want) in pts[1..5].iter().zip([
            (150.0 / 400.0, 0.0),
            (160.0 / 400.0, 0.2),
            (240.0 / 400.0, 0.2),
            (250.0 / 400.0, 0.0),
        ]) {
            assert!(near(*got, want), "{got:?} {want:?}");
        }
        // The bottom edge runs the other way and still cuts upwards, in.
        let (pts, _) = notched(&BOX, &[], 2, notch, SPAN, Corner::Sharp).unwrap();
        assert!(near(pts[4], (240.0 / 400.0, 0.8)));
        // The same shape listed anticlockwise cuts the same way.
        let back: Vec<Point> = BOX.iter().rev().copied().collect();
        let (pts, _) = notched(&back, &[], 0, notch, SPAN, Corner::Sharp).unwrap();
        assert!(near(pts[2], (160.0 / 400.0, 0.8)), "{:?}", pts[2]);
    }

    #[test]
    fn a_notch_that_cannot_fit_is_refused_and_a_full_taper_makes_a_v() {
        let wide = Notch {
            width: 400.0,
            depth: 20.0,
            taper: 0.0,
        };
        assert_eq!(notched(&BOX, &[], 0, wide, SPAN, Corner::Sharp), None);
        let tab = Notch {
            width: 100.0,
            depth: -20.0,
            taper: 0.0,
        };
        assert_eq!(notched(&BOX, &[], 0, tab, SPAN, Corner::Sharp), None);
        let v = Notch {
            width: 100.0,
            depth: 20.0,
            taper: 50.0,
        };
        assert_eq!(
            notched(&BOX, &[], 0, v, SPAN, Corner::Sharp)
                .unwrap()
                .0
                .len(),
            7
        );
    }

    #[test]
    fn a_group_moves_as_one_and_stops_together_at_the_box() {
        let out = shifted(&BOX, &[1, 2], (0.5, 0.0));
        assert_eq!(out, BOX);
        let out = shifted(&BOX, &[0, 3], (0.25, 0.5));
        assert_eq!((out[0], out[3]), ((0.25, 0.0), (0.25, 1.0)));
    }

    #[test]
    fn an_edge_reads_and_writes_as_a_length_and_an_angle() {
        let (length, angle) = polar((0.0, 1.0), (1.0, 0.0), (100.0, 100.0));
        assert!((length - 141.42).abs() < 0.01 && (angle - 45.0).abs() < 0.01);
        let end = from_polar((0.5, 0.5), 25.0, 270.0, (100.0, 100.0));
        assert!(near(end, (0.5, 0.75)));
        assert_eq!(aligned(&BOX, &[2], 0, false)[2], (1.0, 0.0));
        assert_eq!(aligned(&BOX, &[2], 0, true)[2], (0.0, 1.0));
    }

    #[test]
    fn the_nearest_edge_is_found_only_within_reach() {
        let line = [(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)];
        assert_eq!(edge_near(&line, true, (30.0, 3.0), 6.0), Some(0));
        assert_eq!(edge_near(&line, true, (2.0, 25.0), 6.0), Some(3));
        assert_eq!(edge_near(&line, false, (2.0, 25.0), 6.0), None);
        assert_eq!(edge_near(&line, true, (50.0, 25.0), 6.0), None);
    }
}
