// SPDX-License-Identifier: GPL-3.0-only
//! Coordinate conversion and point ordering for the supported curve kinds.

use super::*;

#[test]
fn adding_near_a_long_segments_end_does_not_pick_the_next_short_leg() {
    let points = [(0.0, 0.0), (1.0, 0.0), (1.0, 0.1)];
    assert_eq!(insert_at(&points, (0.9, 0.01), Shape::Points), 1);
    assert_eq!(
        insert_at(&[(0.5, 0.5), (0.5, 0.5)], (0.0, 0.0), Shape::Points),
        1
    );
}

#[test]
fn an_envelope_round_trips_through_the_screen_and_back() {
    // A horizontal bank's profile is cut from the bottom, so a value of
    // 1.0 is at the top of the box and 0.0 at the bottom.
    let kind = Kind::SegBar {
        value: 0.0,
        segments: 4,
        gap: 1,
        fill: copilot::Color::WHITE,
        fill_to: copilot::Color::WHITE,
        track: copilot::Color::BLACK,
        track_shape: copilot::widget::TrackShape::Lit,
        cursor: None,
        cursor_size: 0,
        lights: copilot::widget::Lights::Bar,
        zones: Vec::new(),
        vertical: false,
        profile: vec![0.25, 1.0],
        height: 1.0,
        divisions: 0,
        div_gap: 1,
        accent: None,
        edges: Default::default(),
        columns: Default::default(),
    };
    let shape = Shape::Envelope { vertical: false };
    let pts = handles(&kind, shape);
    assert_eq!(pts.len(), 2);
    assert!((pts[0].1 - 0.75).abs() < 1e-6, "0.25 up is 0.75 down");
    assert!(pts[0].0 < pts[1].0, "the handles run along the bank");
    assert_eq!(to_scene(&pts, shape), "[0.25, 1]");
}

#[test]
fn a_vertical_bank_measures_across_the_other_way() {
    let shape = Shape::Envelope { vertical: true };
    // Value along x, position up the screen: the first cell is at the
    // bottom, which is the largest y.
    let pts = vec![(0.5, 0.75), (1.0, 0.25)];
    assert_eq!(to_scene(&pts, shape), "[0.5, 1]");
}

#[test]
fn points_are_written_as_pairs_and_a_series_as_heights() {
    assert_eq!(
        to_scene(&[(0.0, 1.0), (0.5, 0.0)], Shape::Points),
        "[[0, 1], [0.5, 0]]"
    );
    assert_eq!(
        to_scene(&[(0.0, 0.75), (1.0, 0.0)], Shape::Series),
        "[0.25, 1]"
    );
}

#[test]
fn a_new_point_lands_in_order_along_the_curve() {
    let row = vec![(0.0, 0.5), (0.5, 0.5), (1.0, 0.5)];
    let e = Shape::Envelope { vertical: false };
    assert_eq!(insert_at(&row, (0.25, 0.1), e), 1);
    assert_eq!(insert_at(&row, (0.75, 0.1), e), 2);
    assert_eq!(insert_at(&row, (2.0, 0.1), e), 3, "past the end goes last");
    assert_eq!(insert_at(&[], (0.5, 0.5), e), 0);
}

#[test]
fn a_new_point_on_a_shape_lands_on_the_leg_it_was_aimed_at() {
    // A triangle: a click near the middle of the second leg belongs
    // between its two ends, not at the end of the row.
    let tri = vec![(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)];
    assert_eq!(insert_at(&tri, (0.75, 0.5), Shape::Points), 2);
    assert_eq!(insert_at(&tri, (0.25, 0.5), Shape::Points), 1);
}

/// The kind a one-widget scene of `fields` builds.
fn built(fields: &str) -> Kind {
    let src = format!(r#"{{"width":10,"height":10,"root":{{"rect":[0,0,10,10],{fields}}}}}"#);
    let tree =
        copilot::scene::build(&copilot::scene::parse(&src).expect("parses")).expect("builds");
    let root = tree.get(copilot::widget::ROOT).expect("a root");
    tree.get(root.children[0]).expect("the widget").kind.clone()
}

#[test]
fn every_curve_bearing_kind_offers_one_and_others_do_not() {
    for (fields, want) in [
        (r#""type":"line""#, (Shape::Points, "points")),
        (r#""type":"polygon""#, (Shape::Points, "points")),
        (r#""type":"panel""#, (Shape::Points, "points")),
        (r#""type":"roundrect""#, (Shape::Points, "points")),
        (r#""type":"metal""#, (Shape::Points, "points")),
        // Several outlines are shaped one at a time.
        (
            r#""type":"led","points":[[[0,0],[1,0],[1,1]],[[0,0],[0,1],[0.4,1]]]"#,
            (Shape::Points, "points"),
        ),
        (r#""type":"chart""#, (Shape::Series, "values")),
        (
            r#""type":"segbar""#,
            (Shape::Envelope { vertical: false }, "profile"),
        ),
        (
            r#""type":"segbar","vertical":true"#,
            (Shape::Envelope { vertical: true }, "profile"),
        ),
    ] {
        assert_eq!(Shape::of(&built(fields)), Some(want), "{fields}");
    }
    for fields in [
        r#""type":"bar""#,
        r#""type":"arc""#,
        r#""type":"label","text":"x""#,
    ] {
        assert_eq!(Shape::of(&built(fields)), None, "{fields}");
    }
}

#[test]
fn a_bar_along_a_path_offers_the_bands_the_renderer_draws_it_with() {
    let kind = built(
        r##""type":"sweep","points":[[0,1],[1,0]],"fill":"#ff0000","zones":[{"at":0,"color":"#ffc83c"}]"##,
    );
    let bands = crate::zones_ui::zones_of(&kind).expect("a sweep has bands");
    assert_eq!(bands.len(), 1);
    assert_eq!(
        crate::zones_ui::fill_of(&kind),
        copilot::Color::rgb(255, 0, 0)
    );
}

#[test]
fn only_a_filled_piece_has_a_corner_radius_to_set_while_shaping() {
    assert_eq!(Shape::radius(&built(r#""type":"panel""#)), Some(0));
    assert_eq!(
        Shape::radius(&built(r#""type":"metal","radius":7"#)),
        Some(7)
    );
    assert_eq!(
        Shape::radius(&built(r#""type":"polygon","radius":3"#)),
        Some(3)
    );
    assert_eq!(Shape::radius(&built(r#""type":"line""#)), None);
}
