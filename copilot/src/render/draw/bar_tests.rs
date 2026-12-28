// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the smooth bar.

use super::tests::*;
use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::widget::Kind;
use crate::{Color, Rect};

fn bar(value: f32, vertical: bool) -> Kind {
    Kind::Bar {
        value,
        fill: Color::WHITE,
        track: Color::TRANSPARENT,
        zones: alloc::vec::Vec::new(),

        vertical,
    }
}

#[test]
fn a_horizontal_bar_fills_from_the_left() {
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(0.5, false),
        Rect::new(0, 0, 10, 2),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 10, "half of 10 wide, 2 tall");
    assert!(is_set(&s, 4, 0));
    assert!(!is_set(&s, 5, 0), "the right half must stay clear");
}

#[test]
fn a_vertical_bar_grows_upward_from_the_bottom() {
    // A fuel gauge that filled downward would read exactly backwards.
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(0.5, true),
        Rect::new(0, 0, 2, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 10);
    assert!(is_set(&s, 0, 9), "the bottom row must be filled");
    assert!(!is_set(&s, 0, 4), "the top half must stay clear");
}

#[test]
fn a_full_bar_covers_its_whole_rectangle() {
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(1.0, false),
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 100);
}

#[test]
fn an_empty_bar_draws_no_fill() {
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(0.0, false),
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_bar_value_out_of_range_is_clamped_not_wrapped() {
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(9.0, false),
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 100);

    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(-9.0, false),
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_nan_bar_value_is_treated_as_empty_rather_than_panicking() {
    // NaN fails every comparison, so a naive clamp leaves it NaN and the
    // cast to a pixel count is then implementation-defined.
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(f32::NAN, false),
        Rect::new(0, 0, 10, 10),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 0);
}

#[test]
fn a_bar_track_is_drawn_under_the_fill() {
    let mut s = surf(10, 10);
    let k = Kind::Bar {
        value: 0.5,
        fill: Color::rgb(255, 0, 0),
        track: Color::rgb(0, 0, 255),
        zones: alloc::vec::Vec::new(),
        vertical: false,
    };
    draw_kind(
        &mut s,
        &k,
        Rect::new(0, 0, 10, 1),
        FULL,
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(px(&s, 0, 0), [0, 0, 255, 255], "left half is the fill");
    assert_eq!(px(&s, 9, 0), [255, 0, 0, 255], "right half is the track");
}

#[test]
fn a_bar_clipped_to_a_damage_rect_stays_inside_it() {
    let mut s = surf(10, 10);
    draw_kind(
        &mut s,
        &bar(1.0, false),
        Rect::new(0, 0, 10, 10),
        Rect::new(0, 0, 2, 2),
        res(&ImageTable::new(), &AnimTable::new(), &font()),
        false,
    );
    assert_eq!(count_set(&s), 4);
}
