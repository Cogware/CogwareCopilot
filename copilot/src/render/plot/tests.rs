// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the polyline and the chart.

use super::*;
use crate::widget::Kind;
use crate::{MemorySurface, PixelFormat, Size};

pub(super) const FULL: Rect = Rect::new(0, 0, 64, 64);

pub(super) fn surf() -> MemorySurface {
    MemorySurface::new(Size { w: 64, h: 64 }, PixelFormat::Bgrx8888)
}

pub(super) fn lit(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4] != [0, 0, 0, 0]
}

/// The (b, g, r) at a pixel.
pub(super) fn rgb(s: &MemorySurface, x: usize, y: usize) -> (u8, u8, u8) {
    let o = y * s.stride() + x * 4;
    (s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o])
}

/// A style drawing a bare trace in `stroke`, with no bands and no fade.
pub(super) fn plain(stroke: Color) -> ChartStyle {
    ChartStyle {
        width: 1,
        stroke,
        fill: Color::TRANSPARENT,
        warn: 2.0,
        warn_stroke: Color::WHITE,
        warn_fill: Color::WHITE,
        danger: 2.0,
        danger_stroke: Color::WHITE,
        danger_fill: Color::WHITE,
        fade_to: None,
        newest: Newest::Right,
    }
}

#[test]
fn a_banded_trace_changes_colour_where_it_crosses_the_threshold() {
    // The vertical gradient: what a reading *means* rather than how old
    // it is. A trace that runs over the redline is red where it is over
    // it and not before.
    let mut s = surf();
    let style = ChartStyle {
        warn: 0.5,
        warn_stroke: Color::rgb(255, 0, 0),
        ..plain(Color::rgb(0, 255, 0))
    };
    chart(&mut s, FULL, FULL, &[0.1, 0.2, 0.9, 0.95], style, false);
    let red = (0..64).any(|y| (0..64).any(|x| rgb(&s, x, y) == (255, 0, 0)));
    let green = (0..64).any(|y| (0..64).any(|x| rgb(&s, x, y) == (0, 255, 0)));
    assert!(
        red && green,
        "the trace did not band: red {red}, green {green}"
    );
}

#[test]
fn a_faded_trace_is_weakest_at_its_oldest_end() {
    // The horizontal gradient: how old a sample is. The newest keeps the
    // colour it was given and the oldest is on its way to the panel.
    let mut s = surf();
    let style = ChartStyle {
        fade_to: Some(Color::BLACK),
        ..plain(Color::rgb(0, 255, 0))
    };
    chart(&mut s, FULL, FULL, &[0.5; 8], style, false);
    let strongest = |x: usize| (0..64).map(|y| rgb(&s, x, y).1).max().unwrap_or(0);
    assert!(
        strongest(60) > strongest(3),
        "the oldest end was not the faintest"
    );
}

#[test]
fn a_chart_drawn_the_other_way_puts_its_newest_sample_at_the_left() {
    // Same series, same fade, mirrored: which end the history runs to is
    // a house style, not a fact about the data.
    let (mut right, mut left) = (surf(), surf());
    let style = ChartStyle {
        fade_to: Some(Color::BLACK),
        ..plain(Color::rgb(0, 255, 0))
    };
    chart(&mut right, FULL, FULL, &[0.5; 8], style, false);
    chart(
        &mut left,
        FULL,
        FULL,
        &[0.5; 8],
        ChartStyle {
            newest: Newest::Left,
            ..style
        },
        false,
    );
    let strongest =
        |s: &MemorySurface, x: usize| (0..64).map(|y| rgb(s, x, y).1).max().unwrap_or(0);
    assert!(strongest(&right, 60) > strongest(&right, 3));
    assert!(
        strongest(&left, 3) > strongest(&left, 60),
        "it did not flip"
    );
}

#[test]
fn an_unbanded_unfaded_trace_is_what_it_always_was() {
    // The defaults every scene written before this existed carries.
    let mut s = surf();
    chart(&mut s, FULL, FULL, &[0.2, 0.8], plain(Color::WHITE), false);
    // A fifth and four fifths of the way up sixty-three rows.
    assert!(top_of(&s, 0).is_some_and(|y| (50..=51).contains(&y)));
    assert!(top_of(&s, 63).is_some_and(|y| (12..=13).contains(&y)));
    let tinted = (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(&s, x, y) && rgb(&s, x, y) != (255, 255, 255))
        .count();
    assert_eq!(tinted, 0, "a plain trace is one colour from end to end");
}

#[test]
fn a_stroke_ramps_from_one_colour_to_the_other_along_its_length() {
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.0), (0.25, 0.0), (0.5, 0.0), (0.75, 0.0), (1.0, 0.0)],
        1,
        Color::rgb(255, 0, 0),
        Color::rgb(0, 0, 255),
        false,
        false,
    );
    let (near, far) = (rgb(&s, 1, 0), rgb(&s, 62, 0));
    assert!(near.0 > near.2, "the near end is not the first colour");
    assert!(far.2 > far.0, "the far end is not the second colour");
}

#[test]
fn a_stroke_given_one_colour_twice_is_flat() {
    // The default every scene written before the ramp existed gets: the
    // two ends are the same colour, so nothing about it may vary.
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.0), (0.5, 0.0), (1.0, 0.0)],
        1,
        Color::rgb(200, 100, 50),
        Color::rgb(200, 100, 50),
        false,
        false,
    );
    assert_eq!(rgb(&s, 1, 0), rgb(&s, 62, 0), "a flat stroke varied");
}

#[test]
fn a_ramp_follows_the_path_rather_than_the_segment_count() {
    // One long hop and one short one: colouring per segment would put the
    // halfway colour at the join, which is three quarters of the way
    // along. Measuring the path puts it where the eye expects.
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.0), (0.75, 0.0), (1.0, 0.0)],
        1,
        Color::rgb(255, 0, 0),
        Color::rgb(0, 0, 255),
        false,
        false,
    );
    // The long first segment is centred at 37% along, so it must still be
    // mostly the starting colour rather than the midpoint of the ramp.
    let long = rgb(&s, 30, 0);
    assert!(long.0 > long.2, "the long segment jumped ahead of the ramp");
}

pub(super) fn count(s: &MemorySurface) -> usize {
    (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| lit(s, x, y))
        .count()
}

/// The topmost lit row in a column, if any.
pub(super) fn top_of(s: &MemorySurface, x: usize) -> Option<usize> {
    (0..64).find(|&y| lit(s, x, y))
}

#[test]
fn a_polyline_spans_its_box_corner_to_corner() {
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 0.0), (1.0, 1.0)],
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    assert!(lit(&s, 0, 0), "starts at the top-left");
    assert!(lit(&s, 63, 63), "ends at the bottom-right");
}

#[test]
fn a_stroke_along_the_edge_of_its_box_is_painted_where_only_its_overhang_is_asked_for() {
    // A box one pixel high holding a stroke two wide: half of it lies on
    // the row below the box.
    let at = Rect::new(4, 20, 40, 1);
    let stroke = Kind::Line {
        points: alloc::vec![(0.0, 0.9), (1.0, 0.9)],
        width: 2,
        color: Color::WHITE,
        color_to: Color::WHITE,
        closed: false,
        pen: Default::default(),
    };
    let (images, anims) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
    );
    let font = crate::font::default_font();
    let res = crate::render::Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let draw = |clip: Rect, antialias: bool| {
        let mut s = surf();
        crate::render::draw_kind(&mut s, &stroke, at, clip, res, antialias);
        s
    };
    for antialias in [false, true] {
        let whole = draw(FULL, antialias);
        let below = (0..64).filter(|x| lit(&whole, *x, 21)).count();
        if below == 0 {
            continue;
        }
        let part = draw(Rect::new(0, 21, 64, 1), antialias);
        let row = |s: &MemorySurface| s.pixels()[21 * s.stride()..22 * s.stride()].to_vec();
        assert_eq!(row(&part), row(&whole), "antialias {antialias}");
    }
    let soft = draw(FULL, true);
    assert!((0..64).any(|x| lit(&soft, x, 21)), "nothing overhangs");
}

#[test]
fn a_polyline_is_normalised_to_its_box() {
    // The same points in a smaller box must land inside that box.
    let mut s = surf();
    let at = Rect::new(10, 10, 20, 20);
    polyline(
        &mut s,
        at,
        FULL,
        &[(0.0, 0.0), (1.0, 1.0)],
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    assert!(lit(&s, 10, 10));
    assert!(lit(&s, 29, 29));
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (10..30).contains(&x) && (10..30).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_polyline_joins_every_segment() {
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)],
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    assert!(lit(&s, 0, 63), "first point");
    assert!(
        top_of(&s, 31).is_some_and(|y| y < 4),
        "the peak in the middle"
    );
    assert!(lit(&s, 63, 63), "last point");
}

#[test]
fn a_closed_polyline_draws_more_than_an_open_one() {
    let pts = [(0.1, 0.1), (0.9, 0.1), (0.5, 0.9)];
    let mut open = surf();
    let mut shut = surf();
    polyline(
        &mut open,
        FULL,
        FULL,
        &pts,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    polyline(
        &mut shut,
        FULL,
        FULL,
        &pts,
        1,
        Color::WHITE,
        Color::WHITE,
        true,
        false,
    );
    assert!(
        count(&shut) > count(&open),
        "the closing segment adds pixels"
    );
}

#[test]
fn a_closed_two_point_polyline_does_not_double_draw() {
    let pts = [(0.1, 0.1), (0.9, 0.9)];
    let mut open = surf();
    let mut shut = surf();
    polyline(
        &mut open,
        FULL,
        FULL,
        &pts,
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    polyline(
        &mut shut,
        FULL,
        FULL,
        &pts,
        1,
        Color::WHITE,
        Color::WHITE,
        true,
        false,
    );
    assert_eq!(
        count(&shut),
        count(&open),
        "a line back over itself adds nothing"
    );
}

#[test]
fn a_polyline_of_fewer_than_two_points_draws_nothing() {
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        FULL,
        &[],
        1,
        Color::WHITE,
        Color::WHITE,
        true,
        false,
    );
    polyline(
        &mut s,
        FULL,
        FULL,
        &[(0.5, 0.5)],
        1,
        Color::WHITE,
        Color::WHITE,
        true,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn a_polyline_respects_the_clip() {
    let mut s = surf();
    polyline(
        &mut s,
        FULL,
        Rect::new(0, 0, 12, 12),
        &[(0.0, 0.0), (1.0, 1.0)],
        3,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    assert!(lit(&s, 5, 5), "the part inside the clip went missing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(!lit(&s, x, y) || (x < 12 && y < 12), "drew at ({x}, {y})");
        }
    }
}

#[test]
fn a_polyline_in_an_empty_box_draws_nothing() {
    let mut s = surf();
    polyline(
        &mut s,
        Rect::new(5, 5, 0, 0),
        FULL,
        &[(0.0, 0.0), (1.0, 1.0)],
        1,
        Color::WHITE,
        Color::WHITE,
        false,
        false,
    );
    assert_eq!(count(&s), 0);
}

#[test]
fn out_of_range_and_nan_points_are_clamped_into_the_box() {
    let mut s = surf();
    let at = Rect::new(8, 8, 16, 16);
    polyline(
        &mut s,
        at,
        FULL,
        &[(-9.0, 40.0), (f32::NAN, f32::NAN), (2.0, -2.0)],
        1,
        Color::WHITE,
        Color::WHITE,
        true,
        false,
    );
    assert!(count(&s) > 0, "the clamped path drew nothing");
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                !lit(&s, x, y) || (8..24).contains(&x) && (8..24).contains(&y),
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}
