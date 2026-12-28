// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the decimal point and the fixed-width field.

use super::tests::*;
use super::*;
use crate::widget::readout::{Cell, cells_into};

/// The cells `text` lays out as, for the tests that care about layout
/// rather than pixels.
fn cells(text: &str) -> alloc::vec::Vec<Cell> {
    let mut buf = [Cell {
        glyph: ' ',
        point: false,
    }; MAX_CELLS];
    let n = cells_into(text, &mut buf);
    buf[..n].to_vec()
}

#[test]
fn a_point_rides_on_a_digit_rather_than_taking_a_cell_of_its_own() {
    // The whole reason an AFR gauge fits: "14.7" is three cells, not four,
    // so the digits sit where a three-digit field puts them.
    let got = cells("14.7");
    assert_eq!(got.len(), 3);
    assert_eq!(
        got[1],
        Cell {
            glyph: '4',
            point: true
        }
    );
    assert_eq!(
        got[2],
        Cell {
            glyph: '7',
            point: false
        }
    );
}

#[test]
fn a_point_with_no_digit_before_it_gets_a_blank_to_sit_on() {
    let got = cells(".5");
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0],
        Cell {
            glyph: ' ',
            point: true
        }
    );
    // And a second point in a row starts another cell rather than being
    // swallowed, so nonsense input stays visible as nonsense.
    assert_eq!(cells("8..").len(), 2);
}

#[test]
fn a_value_longer_than_the_buffer_keeps_its_low_order_end() {
    // The same thing an overlong value does to a field it does not fit:
    // the digits that still move are the last ones.
    let long: alloc::string::String = (0..MAX_CELLS + 4)
        .map(|i| char::from(b'0' + (i % 10) as u8))
        .collect();
    let got = cells(&long);
    assert_eq!(got.len(), MAX_CELLS);
    let want: alloc::vec::Vec<char> = long.chars().skip(4).collect();
    let have: alloc::vec::Vec<char> = got.iter().map(|c| c.glyph).collect();
    assert_eq!(have, want);
}

#[test]
fn a_point_draws_and_a_readout_without_one_draws_none() {
    let mut with = surf();
    let mut without = surf();
    seven_seg(
        &mut with,
        FULL,
        FULL,
        "8.8",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    seven_seg(
        &mut without,
        FULL,
        FULL,
        "88",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    assert!(
        count(&with) > count(&without),
        "the point drew nothing: {} vs {}",
        count(&with),
        count(&without)
    );
    // It sits on the baseline, in the air after the digit it belongs to.
    let bottom = (0..64).any(|x| lit_at(&with, x, 62));
    assert!(bottom, "the point is not on the baseline");
}

#[test]
fn the_unlit_points_appear_only_on_a_readout_that_has_one() {
    // A display with decimal points has them whether or not they are lit;
    // one that never shows a fraction should not grow dark dots.
    let mut decimal = surf();
    let mut whole = surf();
    seven_seg(
        &mut decimal,
        FULL,
        FULL,
        "8.8",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    seven_seg(
        &mut whole,
        FULL,
        FULL,
        "88",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    assert!(count(&decimal) > count(&whole), "no ghosted points");

    let mut ghosted = surf();
    let mut lit = surf();
    seven_seg(
        &mut ghosted,
        FULL,
        FULL,
        "8.8",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    seven_seg(
        &mut lit,
        FULL,
        FULL,
        "8.8.",
        Color::WHITE,
        Color::WHITE,
        3,
        0,
        false,
    );
    assert_eq!(
        count(&ghosted),
        count(&lit),
        "a ghosted point covers the same ground as a lit one"
    );
}

#[test]
fn a_fixed_field_keeps_its_cells_wherever_the_number_is() {
    // Without a fixed field "9" and "188" are drawn at two different cell
    // widths in one box, and a speedometer rearranges itself as it crosses
    // a hundred.
    let mut one = surf();
    let mut three = surf();
    seven_seg(
        &mut one,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        3,
        false,
    );
    seven_seg(
        &mut three,
        FULL,
        FULL,
        "888",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        3,
        false,
    );
    // One eight in a three-cell field covers a third of what three do.
    let (a, b) = (count(&one), count(&three));
    assert!(
        a > 0 && b > 2 * a,
        "{a} and {b} are not one and three cells"
    );
    // And the lone digit is at the right-hand end, where the units go.
    assert!(
        !(0..21).any(|x| (0..64).any(|y| lit_at(&one, x, y))),
        "a one-digit value did not sit at the right of its field"
    );
    assert!((43..64).any(|x| (0..64).any(|y| lit_at(&one, x, y))));
}

#[test]
fn a_value_too_big_for_its_field_keeps_the_digits_that_still_move() {
    let mut wide = surf();
    let mut narrow = surf();
    seven_seg(
        &mut wide,
        FULL,
        FULL,
        "88",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        2,
        false,
    );
    seven_seg(
        &mut narrow,
        FULL,
        FULL,
        "188",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        2,
        false,
    );
    assert_eq!(
        count(&wide),
        count(&narrow),
        "188 in two cells should draw the last two digits"
    );
}

#[test]
fn a_field_wider_than_the_text_is_blank_on_the_left_not_dark() {
    // The spare cells are unlit segments, not nothing: a four-digit panel
    // showing "42" still looks like a four-digit panel.
    let mut s = surf();
    seven_seg(
        &mut s,
        FULL,
        FULL,
        "42",
        Color::WHITE,
        Color::rgb(40, 40, 40),
        3,
        4,
        false,
    );
    let left = (0..16).any(|x| (0..64).any(|y| lit_at(&s, x, y)));
    assert!(left, "the leading cell drew no ghost");
}

#[test]
fn a_zero_digits_field_still_sizes_itself_to_the_text() {
    // The default, and what every scene written before the field existed
    // relies on.
    let mut fixed = surf();
    let mut auto = surf();
    seven_seg(
        &mut fixed,
        FULL,
        FULL,
        "88",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        2,
        false,
    );
    seven_seg(
        &mut auto,
        FULL,
        FULL,
        "88",
        Color::WHITE,
        Color::TRANSPARENT,
        3,
        0,
        false,
    );
    assert_eq!(count(&fixed), count(&auto));
    // Empty text in a fixed field is a field of blanks, not nothing.
    let mut blank = surf();
    seven_seg(
        &mut blank,
        FULL,
        FULL,
        "",
        Color::WHITE,
        Color::WHITE,
        3,
        3,
        false,
    );
    assert!(count(&blank) > 0, "an empty fixed field drew nothing");
}

#[test]
fn a_zero_thickness_still_draws_something() {
    let mut s = surf();
    seven_seg(
        &mut s,
        FULL,
        FULL,
        "8",
        Color::WHITE,
        Color::TRANSPARENT,
        0,
        0,
        false,
    );
    assert!(count(&s) > 0, "a thickness of zero drew nothing at all");
}

#[test]
fn the_letters_seven_bars_can_form_each_have_a_shape() {
    for (ch, want) in [
        ('A', 0x77),
        ('b', 0x7C),
        ('C', 0x39),
        ('c', 0x58),
        ('d', 0x5E),
        ('E', 0x79),
        ('F', 0x71),
        ('H', 0x76),
        ('h', 0x74),
        ('J', 0x1E),
        ('L', 0x38),
        ('n', 0x54),
        ('o', 0x5C),
        ('P', 0x73),
        ('r', 0x50),
        ('t', 0x78),
        ('U', 0x3E),
        ('u', 0x1C),
        ('y', 0x6E),
        ('-', 0x40),
        ('_', 0x08),
    ] {
        assert_eq!(segments(ch), want, "{ch} lit the wrong segments");
        assert!(ink(ch) > 0, "{ch} drew nothing");
    }
    // One shape serves both cases where the bars cannot tell them apart.
    for (small, capital) in [('e', 'E'), ('f', 'F'), ('B', 'b'), ('D', 'd'), ('N', 'n')] {
        assert_eq!(segments(small), segments(capital), "{small} and {capital}");
    }
}

#[test]
fn a_character_the_bars_cannot_form_stays_blank() {
    for ch in ['K', 'M', 'W', 'X', 'x', '?', '°'] {
        assert_eq!(segments(ch), 0, "{ch} lit something");
        assert_eq!(ink(ch), 0, "{ch} drew something");
    }
}
