// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the chart.

use super::tests::*;
use super::*;

#[test]
fn a_flat_chart_draws_a_level_line() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[0.5; 8],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::TRANSPARENT,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    let tops: alloc::vec::Vec<_> = (0..64).filter_map(|x| top_of(&s, x)).collect();
    assert!(tops.len() > 50, "the line should cross most columns");
    let first = tops[0];
    assert!(
        tops.iter().all(|&t| t.abs_diff(first) <= 1),
        "a constant series must not wander: {tops:?}"
    );
}

#[test]
fn a_rising_chart_climbs_from_left_to_right() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[0.0, 0.25, 0.5, 0.75, 1.0],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::TRANSPARENT,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    let left = top_of(&s, 2).expect("a left-hand column");
    let right = top_of(&s, 61).expect("a right-hand column");
    assert!(right < left, "a rising series draws higher on the right");
}

#[test]
fn a_chart_value_of_one_reaches_the_top() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[1.0, 1.0],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::TRANSPARENT,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!((0..2).any(|y| lit(&s, 32, y)), "1.0 sits on the top edge");
}

#[test]
fn a_chart_value_of_zero_sits_on_the_floor() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[0.0, 0.0],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::TRANSPARENT,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!(lit(&s, 32, 63), "0.0 sits on the bottom edge");
    assert!(!lit(&s, 32, 0));
}

#[test]
fn a_filled_chart_paints_the_area_beneath_the_line() {
    let mut stroked = surf();
    let mut filled = surf();
    chart(
        &mut stroked,
        FULL,
        FULL,
        &[0.5; 4],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::TRANSPARENT,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    chart(
        &mut filled,
        FULL,
        FULL,
        &[0.5; 4],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!(
        count(&filled) > count(&stroked) * 4,
        "the fill dwarfs the line"
    );
    assert!(lit(&filled, 32, 62), "filled right down to the floor");
    assert!(!lit(&filled, 32, 2), "and not above the series");
}

#[test]
fn a_chart_with_no_values_draws_nothing() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[],
        ChartStyle {
            width: 2,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_chart_of_one_value_still_fills() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[0.5],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!(count(&s) > 0, "one value is a flat area, not nothing");
}

#[test]
fn a_chart_respects_the_clip() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        Rect::new(0, 48, 16, 16),
        &[0.2, 0.9, 0.4, 0.7],
        ChartStyle {
            width: 2,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    // The series never drops below 0.2, so its fill covers the floor.
    assert!(lit(&s, 8, 60), "the fill inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(!lit(&s, x, y) || (x < 16 && y >= 48), "drew at ({x}, {y})");
        }
    }
}

#[test]
fn a_chart_stays_inside_its_box() {
    let mut s = surf();
    let at = Rect::new(20, 20, 24, 24);
    chart(
        &mut s,
        at,
        FULL,
        &[0.0, 1.0, 0.0, 1.0],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    // The second sample is a full-height column a third of the way across.
    assert!(lit(&s, 28, 40), "the fill inside the box went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (20..44).contains(&x) && (20..44).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn out_of_range_and_nan_values_are_clamped() {
    let mut s = surf();
    let at = Rect::new(8, 8, 20, 20);
    chart(
        &mut s,
        at,
        FULL,
        &[f32::NAN, 40.0, -3.0, f32::INFINITY],
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    // Forty and infinity clamp to full scale, so there is area between.
    assert!(lit(&s, 18, 24), "the clamped samples drew nothing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (8..28).contains(&x) && (8..28).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_transparent_stroke_leaves_only_the_fill() {
    let mut s = surf();
    chart(
        &mut s,
        FULL,
        FULL,
        &[0.5; 4],
        ChartStyle {
            width: 1,
            stroke: Color::TRANSPARENT,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!(count(&s) > 0, "the fill still paints");
    assert!(!lit(&s, 32, 2), "and nothing above the series");
}

#[test]
fn a_chart_with_a_long_series_terminates() {
    let mut s = surf();
    let many: alloc::vec::Vec<f32> = (0..4096).map(|i| (i % 17) as f32 / 16.0).collect();
    chart(
        &mut s,
        FULL,
        FULL,
        &many,
        ChartStyle {
            width: 1,
            stroke: Color::WHITE,
            fill: Color::WHITE,
            warn: 2.0,
            warn_stroke: Color::WHITE,
            warn_fill: Color::WHITE,
            danger: 2.0,
            danger_stroke: Color::WHITE,
            danger_fill: Color::WHITE,
            fade_to: None,
            newest: Newest::Right,
        },
        false,
    );
    assert!(count(&s) > 0);
}

#[test]
fn a_sample_past_full_scale_fills_as_full_scale() {
    // Clamped, two is one: a straight fall from the top-left corner, and
    // the area under it is the triangle a series of one and nought fills.
    let filled = |values: &[f32]| {
        let mut s = surf();
        let style = ChartStyle {
            stroke: Color::TRANSPARENT,
            fill: Color::WHITE,
            ..plain(Color::WHITE)
        };
        chart(&mut s, FULL, FULL, values, style, false);
        s
    };
    let (over, exact) = (filled(&[2.0, 0.0]), filled(&[1.0, 0.0]));
    assert_eq!(
        (top_of(&over, 16), top_of(&over, 32), top_of(&over, 48)),
        (top_of(&exact, 16), top_of(&exact, 32), top_of(&exact, 48)),
        "the area under a clamped sample is not the clamped sample's"
    );
}
