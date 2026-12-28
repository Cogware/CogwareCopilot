// SPDX-License-Identifier: GPL-3.0-only
//! Rounding the corners of an outline, or curving it through its points.
//!
//! Each corner is replaced by an arc that leaves one edge and joins the
//! next, drawn as a few straight pieces. The result is another outline, held
//! on the stack, that the scanline fill takes like any other.

use crate::Rect;
use crate::surface::outline::MOST_POINTS;
use crate::widget::outline::{Corner, Outline};

/// The most points one corner's arc is drawn with.
///
/// Seven pieces round a right angle of radius 40 stray a quarter of a pixel
/// from the true arc.
const PER_CORNER: usize = 8;

/// An outline whose corners have been rounded.
pub(super) struct Rounded {
    points: [(f32, f32); MOST_POINTS],
    len: usize,
}

impl Rounded {
    /// How many points it has.
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Point `i`, in pixels.
    pub(super) fn at(&self, i: usize) -> (f32, f32) {
        self.points[i]
    }
}

/// A square root, which `core` does not offer for `f32`.
pub(super) fn root(v: f32) -> f32 {
    if v.is_nan() || v <= 0.0 {
        return 0.0;
    }
    // Halving the exponent lands within a few percent; each Newton step
    // then doubles the digits, and three reach the last one.
    let mut x = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 {
        x = 0.5 * (x + v / x);
    }
    x
}

/// `p`, or the nearest place to it in the box `at`: a curve that bowed out
/// of its widget's box would be cut off there and leave its line behind.
pub(super) fn held(at: Rect, p: (f32, f32)) -> (f32, f32) {
    // From the middle of the first pixel's near side to the last's, which
    // is where fractions of 0.0 and 1.0 are laid out.
    let last = |from: i32, length: u32| from as f32 + length.saturating_sub(1) as f32;
    (
        p.0.max(at.left() as f32).min(last(at.left(), at.size.w)),
        p.1.max(at.top() as f32).min(last(at.top(), at.size.h)),
    )
}

/// Where the curve through `vertex(0)` to `vertex(n - 1)` is, `t` of the way
/// from point `leg` to the next.
///
/// It leaves each point in the direction of the line between that point's
/// neighbours, at a pace set by the stretch it is entering, so points set
/// unevenly do not throw it into loops.
pub(super) fn curved(
    vertex: impl Fn(usize) -> (f32, f32),
    n: usize,
    closed: bool,
    leg: usize,
    t: f32,
) -> (f32, f32) {
    let (a, b) = (vertex(leg % n), vertex((leg + 1) % n));
    let before = match leg {
        0 if closed => vertex(n - 1),
        0 => a,
        _ => vertex(leg - 1),
    };
    let after = if closed || leg + 2 < n {
        vertex((leg + 2) % n)
    } else {
        b
    };
    let away = |p: (f32, f32), q: (f32, f32)| (q.0 - p.0, q.1 - p.1);
    let long = |(x, y): (f32, f32)| root(x * x + y * y);
    let pace = long(away(a, b));
    let heading = |p, q| {
        let d = away(p, q);
        let length = long(d);
        if length > 0.0 {
            (d.0 / length * pace, d.1 / length * pace)
        } else {
            (0.0, 0.0)
        }
    };
    let (m0, m1) = (heading(before, b), heading(a, after));
    let (t2, t3) = (t * t, t * t * t);
    let (h0, h1) = (2.0 * t3 - 3.0 * t2 + 1.0, 3.0 * t2 - 2.0 * t3);
    let (g0, g1) = (t3 - 2.0 * t2 + t, t3 - t2);
    (
        h0 * a.0 + g0 * m0.0 + h1 * b.0 + g1 * m1.0,
        h0 * a.1 + g0 * m0.1 + h1 * b.1 + g1 * m1.1,
    )
}

/// `outline`, laid out in `at` by `vertex`, curving through its points when it is
/// smooth and otherwise with its corners cut. `None` when it is to be
/// filled as it stands.
pub(super) fn finished(
    vertex: impl Fn(usize) -> (f32, f32),
    n: usize,
    outline: &Outline,
    at: Rect,
) -> Option<Rounded> {
    if !outline.smooth || outline.is_box() {
        return rounded(vertex, n, |i| outline.corner(i));
    }
    let per = (MOST_POINTS / n).min(PER_CORNER);
    if per < 2 {
        return None;
    }
    let mut out = Rounded {
        points: [(0.0, 0.0); MOST_POINTS],
        len: n * per,
    };
    for (k, slot) in out.points[..n * per].iter_mut().enumerate() {
        let bowed = curved(&vertex, n, true, k / per, (k % per) as f32 / per as f32);
        *slot = held(at, bowed);
    }
    Some(out)
}

/// The outline through `vertex(0)` to `vertex(n - 1)`, in pixels, with each
/// corner filleted or chamfered as `corner` says.
///
/// `None` when there is nothing to cut or too many corners to hold, and the
/// outline is to be filled as it stands. A cut never takes more than half of
/// either edge beside its corner, so two neighbours cannot overlap.
pub(super) fn rounded(
    vertex: impl Fn(usize) -> (f32, f32),
    n: usize,
    corner: impl Fn(usize) -> Corner,
) -> Option<Rounded> {
    if n < 3 || (0..n).all(|i| corner(i) == Corner::Sharp) {
        return None;
    }
    let per = (MOST_POINTS / n).min(PER_CORNER);
    if per < 2 {
        return None;
    }
    let mut out = Rounded {
        points: [(0.0, 0.0); MOST_POINTS],
        len: n * per,
    };
    for i in 0..n {
        let (px, py) = vertex(i);
        let (ax, ay) = vertex((i + n - 1) % n);
        let (bx, by) = vertex((i + 1) % n);
        let (la, lb) = (
            root((ax - px) * (ax - px) + (ay - py) * (ay - py)),
            root((bx - px) * (bx - px) + (by - py) * (by - py)),
        );
        let slots = &mut out.points[i * per..(i + 1) * per];
        if la <= 0.0 || lb <= 0.0 || corner(i) == Corner::Sharp {
            slots.fill((px, py));
            continue;
        }
        let (uax, uay) = ((ax - px) / la, (ay - py) / la);
        let (ubx, uby) = ((bx - px) / lb, (by - py) / lb);
        let cos = (uax * ubx + uay * uby).clamp(-1.0, 1.0);
        // How far along each edge the arc begins is the radius over the
        // tangent of half the corner's angle: nothing on a straight run, and
        // without limit as the corner closes to a spike.
        let reach = la.min(lb) / 2.0;
        let (cut, arc) = match corner(i) {
            Corner::Sharp => (0.0, false),
            Corner::Chamfer(back) => ((back as f32).min(reach), false),
            Corner::Fillet(_) if cos >= 1.0 => (reach, true),
            Corner::Fillet(radius) => (
                (radius as f32 * root((1.0 + cos) / (1.0 - cos))).min(reach),
                true,
            ),
        };
        let (sx, sy) = (px + uax * cut, py + uay * cut);
        let (ex, ey) = (px + ubx * cut, py + uby * cut);
        // A conic through the two tangent points, pulled towards the corner
        // by the sine of half its angle, is the circle's arc exactly. Not
        // pulled at all it is the straight cut of a chamfer.
        let weight = if arc { root((1.0 - cos) / 2.0) } else { 0.0 };
        for (k, slot) in slots.iter_mut().enumerate() {
            let t = k as f32 / (per - 1) as f32;
            let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * weight, t * t);
            let all = a + b + c;
            *slot = (
                (a * sx + b * px + c * ex) / all,
                (a * sy + b * py + c * ey) / all,
            );
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [(f32, f32); 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];

    #[test]
    fn a_root_is_right_to_the_last_digit_that_matters() {
        for v in [0.25f32, 1.0, 2.0, 144.0, 1.0e6, 3.3e-5] {
            let r = root(v);
            assert!((r * r - v).abs() <= v * 1.0e-5, "{v}: {r}");
        }
        assert_eq!(root(0.0), 0.0);
        assert_eq!(root(-4.0), 0.0);
        assert_eq!(root(f32::NAN), 0.0);
    }

    #[test]
    fn a_square_corner_becomes_a_quarter_circle() {
        let o = rounded(|i| SQUARE[i], 4, |_| Corner::Fillet(20)).unwrap();
        assert_eq!(o.len(), 32);
        // The first corner is the top-left one: its arc runs from the left
        // edge to the top edge about a centre 20 in from both.
        let (first, last) = (o.at(0), o.at(7));
        assert!((first.0 - 0.0).abs() < 0.01 && (first.1 - 20.0).abs() < 0.01);
        assert!((last.0 - 20.0).abs() < 0.01 && (last.1 - 0.0).abs() < 0.01);
        for k in 0..8 {
            let (x, y) = o.at(k);
            let d = root((x - 20.0) * (x - 20.0) + (y - 20.0) * (y - 20.0));
            assert!((d - 20.0).abs() < 0.01, "point {k} is {d} from the centre");
        }
    }

    #[test]
    fn a_radius_too_large_stops_at_half_of_each_edge() {
        let o = rounded(|i| SQUARE[i], 4, |_| Corner::Fillet(500)).unwrap();
        assert!((o.at(0).1 - 50.0).abs() < 0.01);
        assert!((o.at(7).0 - 50.0).abs() < 0.01);
    }

    #[test]
    fn a_chamfer_cuts_straight_across_and_each_corner_is_its_own() {
        let o = rounded(
            |i| SQUARE[i],
            4,
            |i| match i {
                0 => Corner::Chamfer(10),
                2 => Corner::Fillet(20),
                _ => Corner::Sharp,
            },
        )
        .unwrap();
        // Top-left: every point on the line from (0, 10) to (10, 0).
        for k in 0..8 {
            let (x, y) = o.at(k);
            assert!((x + y - 10.0).abs() < 0.01, "point {k} is off the cut");
        }
        // Top-right is sharp: all of its points are the corner itself.
        assert!((8..16).all(|k| o.at(k) == (100.0, 0.0)));
        // Bottom-right is an arc about (80, 80).
        let (x, y) = o.at(20);
        let d = root((x - 80.0) * (x - 80.0) + (y - 80.0) * (y - 80.0));
        assert!((d - 20.0).abs() < 0.01);
    }

    #[test]
    fn nothing_to_round_leaves_the_outline_alone() {
        assert!(rounded(|i| SQUARE[i], 4, |_| Corner::Sharp).is_none());
        assert!(rounded(|i| SQUARE[i], 2, |_| Corner::Fillet(8)).is_none());
        assert!(rounded(|_| (0.0, 0.0), MOST_POINTS, |_| Corner::Fillet(8)).is_none());
    }

    #[test]
    fn points_on_top_of_each_other_and_straight_runs_stay_finite() {
        let pts = [
            (0.0, 0.0),
            (0.0, 0.0),
            (50.0, 0.0),
            (100.0, 0.0),
            (100.0, 80.0),
        ];
        let o = rounded(|i| pts[i], 5, |_| Corner::Fillet(10)).unwrap();
        assert!((0..o.len()).all(|i| o.at(i).0.is_finite() && o.at(i).1.is_finite()));
        // The point in the middle of the straight top edge does not move.
        let per = o.len() / 5;
        assert!((0..per).all(|k| {
            let (x, y) = o.at(2 * per + k);
            (x - 50.0).abs() < 0.01 && y.abs() < 0.01
        }));
    }
}
