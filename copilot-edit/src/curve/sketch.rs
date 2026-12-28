// SPDX-License-Identifier: GPL-3.0-only
//! What makes shaping an outline feel like sketching one: points that snap
//! into line, a drag held to one axis, a shape mirrored about its middle,
//! and the corner cuts kept with the corners they belong to.

use copilot::widget::outline::{Corner, Outline};

/// A point as the curve mode holds it: a fraction of the widget's box.
pub(super) type Point = (f32, f32);

/// The shapes an outline can be started from, each filling the box.
pub(super) const STARTS: &[(&str, &[Point])] = &[
    (
        "Rectangle",
        &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
    ),
    (
        "Trapezoid",
        &[(0.15, 0.0), (0.85, 0.0), (1.0, 1.0), (0.0, 1.0)],
    ),
    ("Triangle", &[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]),
    ("Diamond", &[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
    (
        "Hexagon",
        &[
            (0.25, 0.0),
            (0.75, 0.0),
            (1.0, 0.5),
            (0.75, 1.0),
            (0.25, 1.0),
            (0.0, 0.5),
        ],
    ),
    (
        "Chevron",
        &[
            (0.0, 0.0),
            (0.7, 0.0),
            (1.0, 0.5),
            (0.7, 1.0),
            (0.0, 1.0),
            (0.3, 0.5),
        ],
    ),
    (
        "Raised centre",
        &[
            (0.0, 0.3),
            (0.15, 0.3),
            (0.2, 0.0),
            (0.8, 0.0),
            (0.85, 0.3),
            (1.0, 0.3),
            (1.0, 1.0),
            (0.0, 1.0),
        ],
    ),
    (
        "Notched top",
        &[
            (0.0, 0.0),
            (0.2, 0.0),
            (0.25, 0.3),
            (0.75, 0.3),
            (0.8, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ],
    ),
];

/// How close two points are before they count as on the mirror line or on
/// top of each other, as a fraction of the box.
const SAME: f32 = 1.0e-4;

/// Where a dragged point lands once it has been pulled onto the nearest
/// line worth being on, and which lines those were.
///
/// The lines are the box's edges and centre lines and every other point's
/// own, so two corners can be put level by eye. `reach` is how near counts,
/// in the same units as `size`, the box's size on screen.
pub(super) fn snap(
    points: &[Point],
    moving: usize,
    at: Point,
    size: (f32, f32),
    reach: f32,
) -> (Point, (Option<f32>, Option<f32>)) {
    let pull = |value: f32, extent: f32, of: fn(&Point) -> f32| {
        [0.0, 0.5, 1.0]
            .into_iter()
            .chain(
                points
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != moving)
                    .map(|(_, p)| of(p)),
            )
            .map(|line| (line, (line - value).abs() * extent.max(1.0)))
            .filter(|(_, gap)| *gap <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(line, _)| line)
    };
    let (x, y) = (pull(at.0, size.0, |p| p.0), pull(at.1, size.1, |p| p.1));
    ((x.unwrap_or(at.0), y.unwrap_or(at.1)), (x, y))
}

/// `at` held to whichever axis the drag from `from` has moved further
/// along, measured on screen so a wide box does not favour one of them.
pub(super) fn locked(from: Point, at: Point, size: (f32, f32)) -> Point {
    let across = (at.0 - from.0).abs() * size.0;
    let down = (at.1 - from.1).abs() * size.1;
    if across >= down {
        (at.0, from.1)
    } else {
        (from.0, at.1)
    }
}

/// The outline made the same on both sides of its middle: the left half
/// copied onto the right, or with `top` the top half onto the bottom.
///
/// The cuts at the corners go with them.
pub(super) fn mirrored(
    points: &[Point],
    corners: &[Corner],
    top: bool,
) -> (Vec<Point>, Vec<Corner>) {
    let along = |p: &Point| if top { p.1 } else { p.0 };
    let flip = |p: Point| {
        if top {
            (p.0, 1.0 - p.1)
        } else {
            (1.0 - p.0, p.1)
        }
    };
    let kept = |p: &Point| along(p) <= 0.5 + SAME;
    let n = points.len();
    // Begin where the kept half begins, so it is read in one run and the
    // copy can be laid back along it.
    let start = (0..n)
        .find(|&i| kept(&points[i]) && !kept(&points[(i + n - 1) % n]))
        .unwrap_or(0);
    let half: Vec<(Point, Corner)> = (0..n)
        .map(|k| (start + k) % n)
        .filter(|&i| kept(&points[i]))
        .map(|i| (points[i], corners.get(i).copied().unwrap_or_default()))
        .collect();
    let mut all = half.clone();
    all.extend(
        half.iter()
            .rev()
            .filter(|(p, _)| (along(p) - 0.5).abs() > SAME)
            .map(|(p, c)| (flip(*p), *c)),
    );
    (
        all.iter().map(|(p, _)| *p).collect(),
        all.iter().map(|(_, c)| *c).collect(),
    )
}

/// Every corner of `outline` spelled out, `n` of them: what a corner list
/// has to be once one corner is given a cut of its own.
pub(super) fn every_corner(outline: Option<&Outline>, n: usize) -> Vec<Corner> {
    (0..n)
        .map(|i| outline.map_or(Corner::Sharp, |o| o.corner(i)))
        .collect()
}

/// An outline as the scene writes it: a plain pair for a corner that takes
/// the `usual` cut, and the cut spelled out on the point where it differs.
pub(super) fn outline_text(points: &[Point], corners: &[Corner], usual: Corner) -> String {
    let entries: Vec<String> = points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let at = format!("[{}, {}]", super::num(*x), super::num(*y));
            match corners.get(i).copied().unwrap_or(usual) {
                corner if corner == usual => at,
                Corner::Sharp => format!("{{ \"at\": {at}, \"fillet\": 0 }}"),
                Corner::Fillet(radius) => format!("{{ \"at\": {at}, \"fillet\": {radius} }}"),
                Corner::Chamfer(back) => format!("{{ \"at\": {at}, \"chamfer\": {back} }}"),
            }
        })
        .collect();
    format!("[{}]", entries.join(", "))
}

/// The outline without the points that change nothing: those lying on the
/// straight run between their neighbours, to within half a pixel of a box
/// `size` across. Never fewer than three are left.
pub(super) fn without_redundant(
    points: &[Point],
    corners: &[Corner],
    size: (f32, f32),
) -> (Vec<Point>, Vec<Corner>) {
    let mut kept: Vec<usize> = (0..points.len()).collect();
    let px = |i: usize| (points[i].0 * size.0, points[i].1 * size.1);
    let mut k = 0;
    while kept.len() > 3 && k < kept.len() {
        let n = kept.len();
        let (a, p, b) = (
            px(kept[(k + n - 1) % n]),
            px(kept[k]),
            px(kept[(k + 1) % n]),
        );
        let (ux, uy) = (b.0 - a.0, b.1 - a.1);
        let run = (ux * ux + uy * uy).sqrt();
        // How far the point stands off the line through its neighbours, and
        // whether it lies between them and not out past one end.
        let off = ((p.0 - a.0) * uy - (p.1 - a.1) * ux).abs() / run.max(1.0e-6);
        let along = (p.0 - a.0) * ux + (p.1 - a.1) * uy;
        if off <= 0.5 && along >= 0.0 && along <= run * run {
            kept.remove(k);
        } else {
            k += 1;
        }
    }
    (
        kept.iter().map(|&i| points[i]).collect(),
        kept.iter()
            .map(|&i| corners.get(i).copied().unwrap_or_default())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: [Point; 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];

    #[test]
    fn a_point_snaps_level_with_another_and_onto_the_centre_line() {
        let points = [(0.2, 0.31), (0.8, 0.9), (0.4, 0.4)];
        // Point 2 dragged near point 0's height and near the centre across.
        let (at, lines) = snap(&points, 2, (0.49, 0.30), (400.0, 200.0), 6.0);
        assert_eq!(at, (0.5, 0.31));
        assert_eq!(lines, (Some(0.5), Some(0.31)));
        // Out of reach of everything it stays where the hand put it.
        let (at, lines) = snap(&points, 2, (0.65, 0.6), (400.0, 200.0), 6.0);
        assert_eq!(at, (0.65, 0.6));
        assert_eq!(lines, (None, None));
    }

    #[test]
    fn a_point_does_not_snap_to_where_it_already_is() {
        let points = [(0.3, 0.3), (0.7, 0.7), (0.1, 0.9)];
        let (at, _) = snap(&points, 0, (0.31, 0.31), (1000.0, 1000.0), 6.0);
        assert_eq!(at, (0.31, 0.31));
    }

    #[test]
    fn a_locked_drag_keeps_the_axis_it_moved_least_along() {
        assert_eq!(locked((0.5, 0.5), (0.8, 0.52), (100.0, 100.0)), (0.8, 0.5));
        assert_eq!(locked((0.5, 0.5), (0.52, 0.1), (100.0, 100.0)), (0.5, 0.1));
        // A wide box: a small fraction across is still the longer move.
        assert_eq!(
            locked((0.5, 0.5), (0.55, 0.6), (1000.0, 100.0)),
            (0.55, 0.5)
        );
    }

    #[test]
    fn mirroring_copies_the_left_half_and_its_corners_onto_the_right() {
        let points = [(0.0, 1.0), (0.1, 0.2), (0.5, 0.0), (0.9, 0.9), (1.0, 1.0)];
        let corners = [Corner::Sharp, Corner::Fillet(8), Corner::Chamfer(4)];
        let (points, corners) = mirrored(&points, &corners, false);
        assert_eq!(
            points,
            [(0.0, 1.0), (0.1, 0.2), (0.5, 0.0), (0.9, 0.2), (1.0, 1.0)]
        );
        assert_eq!(
            corners,
            [
                Corner::Sharp,
                Corner::Fillet(8),
                Corner::Chamfer(4),
                Corner::Fillet(8),
                Corner::Sharp
            ]
        );
    }

    #[test]
    fn mirroring_reads_a_half_that_wraps_round_the_end_of_the_list() {
        // The top half is the last point and the first.
        let points = [(1.0, 0.2), (1.0, 1.0), (0.0, 0.8), (0.0, 0.2)];
        let (points, _) = mirrored(&points, &[], true);
        assert_eq!(points, [(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)]);
        assert_eq!(mirrored(&BOX, &[], false).0.len(), 4);
    }

    #[test]
    fn an_outline_is_written_the_way_the_scene_reads_it() {
        let points = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let corners = [
            Corner::Fillet(4),
            Corner::Fillet(12),
            Corner::Chamfer(6),
            Corner::Sharp,
        ];
        let text = outline_text(&points, &corners, Corner::Fillet(4));
        assert_eq!(
            text,
            r#"[[0, 0], { "at": [1, 0], "fillet": 12 }, { "at": [1, 1], "chamfer": 6 }, { "at": [0, 1], "fillet": 0 }]"#
        );
        let scene = format!(
            r#"{{"width":10,"height":10,"root":{{"type":"metal","rect":[0,0,10,10],"radius":4,"points":{text}}}}}"#
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&scene).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        let outline = crate::curve::outline_of(&tree.get(id).unwrap().kind).unwrap();
        assert_eq!(every_corner(Some(outline), 4), corners);
    }

    #[test]
    fn points_on_a_straight_run_are_the_only_ones_taken_out() {
        // A box with a spare point in the middle of its top and bottom edges.
        let points = [
            (0.0, 0.0),
            (0.5, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.5, 1.0),
            (0.0, 1.0),
        ];
        let corners = [Corner::Fillet(3); 6];
        let (points, corners) = without_redundant(&points, &corners, (200.0, 100.0));
        assert_eq!(points, BOX);
        assert_eq!(corners.len(), 4);
        // A notch a pixel deep is a feature, not a leftover.
        let notched = [(0.0, 0.0), (0.5, 0.02), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert_eq!(without_redundant(&notched, &[], (200.0, 100.0)).0.len(), 5);
        // And a triangle is never cut down to a line.
        let flat = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0)];
        assert_eq!(without_redundant(&flat, &[], (200.0, 100.0)).0.len(), 3);
    }

    #[test]
    fn every_starting_shape_builds_as_an_outline() {
        for (name, points) in STARTS {
            assert!(points.len() >= 3, "{name}");
            assert!(
                points
                    .iter()
                    .all(|p| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1)),
                "{name}"
            );
        }
    }
}
