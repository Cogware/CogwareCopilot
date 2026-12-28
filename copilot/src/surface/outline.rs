// SPDX-License-Identifier: GPL-3.0-only
//! Cutting a filled outline into triangles, for a backend whose hardware
//! draws nothing else.
//!
//! Ears are clipped one at a time, without allocating, and the triangles are
//! only handed over once the whole outline has been cut. One that crosses
//! itself is declined: the even-odd rule leaves holes there that no set of
//! triangles through its own corners describes.

/// The most corners an outline may have to be cut.
pub const MOST_POINTS: usize = 64;

type Point = (f32, f32);

/// Twice the signed area of the triangle `a`, `b`, `c`.
fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Whether the segments `a`-`b` and `c`-`d` cross at a point inside both.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Whether `p` is inside the triangle `a`, `b`, `c` or on its edge,
/// whichever way round it goes.
///
/// On an edge counts: a corner lying along another edge of the outline is
/// where the outline comes into a triangle that looks clear of it.
fn within(p: Point, a: Point, b: Point, c: Point) -> bool {
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0) || (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0)
}

/// Cut the outline through `points` into triangles and hand each to `emit`,
/// returning whether it could be.
///
/// `false`, with nothing handed over, for an outline of more than
/// [`MOST_POINTS`] corners, one with a corner that is not a number, or one
/// that crosses itself. An outline enclosing nothing is `true` and no
/// triangles.
pub fn triangles(points: &[Point], mut emit: impl FnMut([Point; 3])) -> bool {
    let n = points.len();
    if n > MOST_POINTS || points.iter().any(|p| !(p.0.is_finite() && p.1.is_finite())) {
        return false;
    }
    if n < 3 {
        return true;
    }
    for i in 0..n {
        for j in i + 1..n {
            // Neighbours share a corner, which is not a crossing.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            if crossing(a, b, c, d) {
                return false;
            }
        }
    }
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    if area == 0.0 {
        return true;
    }
    let turn = if area > 0.0 { 1.0 } else { -1.0 };

    let mut left = [0u8; MOST_POINTS];
    for (i, slot) in left.iter_mut().enumerate().take(n) {
        *slot = i as u8;
    }
    let mut count = n;
    let mut cut = [[0u8; 3]; MOST_POINTS];
    let mut made = 0;
    while count > 3 {
        let at = |i: usize| points[usize::from(left[i % count])];
        let ear = (0..count).find(|&i| {
            let (a, b, c) = (at(i + count - 1), at(i), at(i + 1));
            let bend = cross(a, b, c) * turn;
            // A corner on a straight run is dropped as an ear of no area.
            bend == 0.0
                || (bend > 0.0
                    && !(0..count).any(|k| {
                        let p = at(k);
                        p != a && p != b && p != c && within(p, a, b, c)
                    }))
        });
        // Nothing left that can be cut: corners on top of one another.
        let Some(i) = ear else {
            return false;
        };
        let (a, b, c) = (
            left[(i + count - 1) % count],
            left[i],
            left[(i + 1) % count],
        );
        if cross(
            points[usize::from(a)],
            points[usize::from(b)],
            points[usize::from(c)],
        ) != 0.0
        {
            cut[made] = [a, b, c];
            made += 1;
        }
        left.copy_within(i + 1..count, i);
        count -= 1;
    }
    cut[made] = [left[0], left[1], left[2]];
    made += 1;
    for [a, b, c] in &cut[..made] {
        emit([
            points[usize::from(*a)],
            points[usize::from(*b)],
            points[usize::from(*c)],
        ]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn cut(points: &[Point]) -> Option<Vec<[Point; 3]>> {
        let mut out = Vec::new();
        triangles(points, |t| out.push(t)).then_some(out)
    }

    fn area(triangles: &[[Point; 3]]) -> f32 {
        triangles
            .iter()
            .map(|[a, b, c]| cross(*a, *b, *c).abs() / 2.0)
            .sum()
    }

    #[test]
    fn a_square_is_two_triangles_of_its_area() {
        let got = cut(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(area(&got), 100.0);
    }

    #[test]
    fn an_arrow_is_cut_without_filling_its_notches() {
        // A turn arrow: a shaft with a head wider than it, so two corners
        // bend the wrong way and a fan from any one corner would fill them.
        let arrow = [
            (4.0, 10.0),
            (4.0, 4.0),
            (2.0, 4.0),
            (5.0, 0.0),
            (8.0, 4.0),
            (6.0, 4.0),
            (6.0, 10.0),
        ];
        let got = cut(&arrow).unwrap();
        assert_eq!(got.len(), 5);
        assert_eq!(area(&got), 2.0 * 6.0 + 6.0 * 4.0 / 2.0);
        // Either way round is the same shape.
        let mut back = arrow;
        back.reverse();
        assert_eq!(area(&cut(&back).unwrap()), area(&got));
    }

    #[test]
    fn a_pointer_with_a_waist_is_cut_to_its_own_area() {
        // The arrow off a dial, turned to point up: its shaft is thinner
        // than its head and its tail, and what lies beside it is not it.
        let shape = [
            (1.0, 0.0),
            (0.78, 0.07),
            (0.78, 0.015),
            (-0.12, 0.015),
            (-0.3, 0.07),
            (-0.24, 0.0),
            (-0.3, -0.07),
            (-0.12, -0.015),
            (0.78, -0.015),
            (0.78, -0.07),
        ];
        let placed: Vec<Point> = shape
            .iter()
            .map(|&(along, across)| (810.0 + across * 120.0, 170.0 - along * 120.0))
            .collect();
        let whole: f32 = (0..placed.len())
            .map(|i| {
                let (a, b) = (placed[i], placed[(i + 1) % placed.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum();
        let got = cut(&placed).unwrap();
        assert!((area(&got) - whole.abs() / 2.0).abs() < 0.01);
        // Nothing beside the shaft, half way up it.
        let beside = (805.0, 110.0);
        assert!(!got.iter().any(|[a, b, c]| within(beside, *a, *b, *c)));
    }

    #[test]
    fn an_outline_that_crosses_itself_is_declined_whole() {
        // A bow tie: even-odd fills its two halves and no triangle through
        // its corners is either of them.
        let mut emitted = 0;
        let took = triangles(
            &[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)],
            |_| {
                emitted += 1;
            },
        );
        assert!(!took);
        assert_eq!(emitted, 0);
    }

    #[test]
    fn a_corner_on_a_straight_run_adds_no_area() {
        let got = cut(&[
            (0.0, 0.0),
            (5.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ])
        .unwrap();
        assert_eq!(area(&got), 100.0);
    }

    #[test]
    fn nothing_enclosed_is_taken_and_draws_nothing() {
        assert_eq!(cut(&[(0.0, 0.0), (5.0, 5.0)]).unwrap().len(), 0);
        assert_eq!(
            cut(&[(0.0, 0.0), (5.0, 5.0), (10.0, 10.0)]).unwrap().len(),
            0
        );
    }

    #[test]
    fn what_cannot_be_cut_is_declined() {
        assert!(cut(&[(0.0, 0.0), (f32::NAN, 1.0), (2.0, 2.0)]).is_none());
        let many: Vec<Point> = (0..=MOST_POINTS).map(|i| (i as f32, 0.0)).collect();
        assert!(cut(&many).is_none());
    }
}
