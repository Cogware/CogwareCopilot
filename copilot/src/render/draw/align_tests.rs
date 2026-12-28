// SPDX-License-Identifier: GPL-3.0-only
//! Tests for how a label sits in its box.

use super::tests::*;
use super::*;
use crate::asset::{AnimTable, ImageTable};
use crate::widget::{Align, Kind, VAlign};
use crate::{Color, Rect};
use alloc::string::String;

/// Draw `text` in a `w`-wide box and report the first and last lit column.
fn ink(text: &str, w: u32, align: Align) -> Option<(usize, usize)> {
    let mut s = surf(w, 16);
    let at = Rect::new(0, 0, w, 16);
    let k = Kind::Label {
        text: String::from(text),
        color: Color::WHITE,
        scale: 1,
        align,
        valign: VAlign::Top,
        font: 0,
    };
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), font());
    draw_kind(&mut s, &k, at, at, res(&images, &anims, &font), false);
    let lit: alloc::vec::Vec<usize> = (0..w as usize)
        .filter(|&x| (0..16).any(|y| is_set(&s, x, y)))
        .collect();
    Some((*lit.first()?, *lit.last()?))
}

/// Draw `text` in a box `h` tall and report the first and last lit row.
fn rows(text: &str, h: u32, valign: VAlign) -> Option<(usize, usize)> {
    let mut s = surf(64, h);
    let at = Rect::new(0, 0, 64, h);
    let k = Kind::Label {
        text: String::from(text),
        color: Color::WHITE,
        scale: 1,
        align: Align::Left,
        valign,
        font: 0,
    };
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), font());
    draw_kind(&mut s, &k, at, at, res(&images, &anims, &font), false);
    let lit: alloc::vec::Vec<usize> = (0..h as usize)
        .filter(|&y| (0..64).any(|x| is_set(&s, x, y)))
        .collect();
    Some((*lit.first()?, *lit.last()?))
}

#[test]
fn a_top_aligned_label_starts_at_the_top_edge() {
    let (first, _) = rows("HI", 40, VAlign::Top).expect("some ink");
    assert!(first < 2, "started at row {first}");
}

#[test]
fn a_bottom_aligned_label_ends_at_the_bottom_edge() {
    let (_, last) = rows("HI", 40, VAlign::Bottom).expect("some ink");
    assert!(last >= 38, "ended at row {last}");
}

#[test]
fn a_middle_aligned_label_has_equal_slack_above_and_below() {
    let h = 40usize;
    let (first, last) = rows("HI", h as u32, VAlign::Middle).expect("some ink");
    let above = first;
    let below = h - 1 - last;
    // The glyph cell is taller than its ink, so allow the descender gap;
    // what matters is that the two margins agree with each other.
    assert!(
        above.abs_diff(below) <= 2,
        "slack {above} above against {below} below"
    );
}

#[test]
fn vertical_alignment_does_not_change_how_tall_the_text_is() {
    let heights: alloc::vec::Vec<usize> = [VAlign::Top, VAlign::Middle, VAlign::Bottom]
        .into_iter()
        .map(|v| {
            let (f, l) = rows("HI", 40, v).expect("some ink");
            l - f
        })
        .collect();
    assert_eq!(heights[0], heights[1]);
    assert_eq!(heights[1], heights[2]);
}

#[test]
fn text_taller_than_its_box_still_starts_at_the_top() {
    // Centring would push the top of the glyphs off the edge, and the top
    // is the half that makes a letter recognisable.
    for v in [VAlign::Middle, VAlign::Bottom] {
        let (first, _) = rows("HI", 4, v).expect("some ink");
        assert!(first < 2, "{v:?} started at row {first}");
    }
}

#[test]
fn a_left_aligned_label_starts_at_the_left_edge() {
    let (first, _) = ink("HI", 64, Align::Left).expect("some ink");
    assert!(first < 2, "started at column {first}");
}

#[test]
fn a_right_aligned_label_ends_at_the_right_edge() {
    let (_, last) = ink("HI", 64, Align::Right).expect("some ink");
    assert!(last >= 62, "ended at column {last}");
}

#[test]
fn a_centred_label_has_equal_slack_on_both_sides() {
    // "HH" rather than a narrower glyph: alignment centres the font's
    // fixed cells, and a letter whose ink stops short of its cell edge
    // would make the measurement disagree with the intent by that gap.
    let w = 64usize;
    let (first, last) = ink("HH", w as u32, Align::Center).expect("some ink");
    let left = first;
    let right = w - 1 - last;
    // Odd slack cannot split evenly, so one pixel of difference is exact.
    assert!(
        left.abs_diff(right) <= 1,
        "slack {left} on the left against {right} on the right"
    );
}

#[test]
fn alignment_does_not_change_how_wide_the_text_is() {
    let widths: alloc::vec::Vec<usize> = [Align::Left, Align::Center, Align::Right]
        .into_iter()
        .map(|a| {
            let (f, l) = ink("HELLO", 100, a).expect("some ink");
            l - f
        })
        .collect();
    assert_eq!(widths[0], widths[1]);
    assert_eq!(widths[1], widths[2]);
}

#[test]
fn text_too_wide_for_its_box_still_starts_at_the_left() {
    // Centring would otherwise push the opening characters off the left
    // edge, losing the half a reader scans first.
    for align in [Align::Center, Align::Right] {
        let (first, _) = ink("MUCH TOO LONG FOR THIS", 20, align).expect("some ink");
        assert!(first < 2, "{align:?} started at column {first}");
    }
}

#[test]
fn an_empty_label_draws_nothing_whatever_its_alignment() {
    for align in [Align::Left, Align::Center, Align::Right] {
        assert!(ink("", 64, align).is_none(), "{align:?} drew something");
    }
}
