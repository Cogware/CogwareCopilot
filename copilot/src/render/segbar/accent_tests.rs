// SPDX-License-Identifier: GPL-3.0-only
//! Tests for a bank's accent cells.

use super::segbar_tests::{DANGER, FULL, LIT, OFF, bgr, px, surf};
use super::*;

const MARK: Color = Color::rgb(0, 0, 255);
const DIM: Color = Color::rgb(0, 0, 60);

/// Eight touching cells, each eight pixels wide, lit to `value`.
fn bank(value: f32, accent: Option<Accent>, zones: &[Zone], cursor: Option<Color>) -> [[u8; 3]; 8] {
    let mut s = surf();
    seg_bar_accented(
        &mut s,
        FULL,
        FULL,
        value,
        1.0,
        8,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Box,
        zones,
        cursor,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        accent,
        false,
    );
    core::array::from_fn(|i| px(&s, i * 8 + 4, 32))
}

fn every(every: u32, from: u32, track: Option<Color>) -> Option<Accent> {
    Some(Accent {
        color: MARK,
        track,
        every,
        from,
    })
}

#[test]
fn every_nth_cell_takes_the_accent_and_the_rest_are_as_they_were() {
    let plain = bank(1.0, None, &[], None);
    let cells = bank(1.0, every(3, 0, None), &[], None);
    for i in 0..8 {
        let want = if i % 3 == 0 { bgr(MARK) } else { plain[i] };
        assert_eq!(cells[i], want, "cell {i}");
    }
    let shifted = bank(1.0, every(3, 2, None), &[], None);
    let marked: [bool; 8] = core::array::from_fn(|i| shifted[i] == bgr(MARK));
    assert_eq!(
        marked,
        [false, false, true, false, false, true, false, false]
    );
}

#[test]
fn an_unlit_accent_cell_is_the_track_unless_it_has_a_colour_of_its_own() {
    let cells = bank(0.5, every(2, 0, None), &[], None);
    assert_eq!(cells[2], bgr(MARK), "lit");
    assert_eq!(cells[6], bgr(OFF), "past the reading");
    let cells = bank(0.5, every(2, 0, Some(DIM)), &[], None);
    assert_eq!((cells[6], cells[7]), (bgr(DIM), bgr(OFF)));
    // The same colour both ways is a mark that never goes out.
    let cells = bank(0.0, every(2, 0, Some(MARK)), &[], None);
    assert_eq!((cells[0], cells[1]), (bgr(MARK), bgr(OFF)));
}

#[test]
fn an_accent_shows_through_a_band_but_not_over_the_marker() {
    let red = [Zone {
        at: 0.0,
        color: DANGER,
        cursor: None,
        track: None,
    }];
    let cells = bank(1.0, every(4, 0, None), &red, None);
    assert_eq!(
        (cells[0], cells[1], cells[4]),
        (bgr(MARK), bgr(DANGER), bgr(MARK))
    );
    // Five cells lit, so the marker stands on cell 4, which is an accent cell.
    let cursor = Color::rgb(255, 255, 255);
    let cells = bank(0.625, every(4, 0, None), &[], Some(cursor));
    assert_eq!((cells[0], cells[4]), (bgr(MARK), bgr(cursor)));
}

#[test]
fn an_unlit_cell_inside_a_band_takes_that_bands_unlit_colour() {
    let dim_red = Color::rgb(60, 0, 0);
    let bands = [
        Zone {
            at: 0.0,
            color: LIT,
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.75,
            color: DANGER,
            cursor: None,
            track: Some(dim_red),
        },
    ];
    // Two cells lit: the rest are the bank's own unlit colour up to the
    // band, and the band's from there.
    let cells = bank(0.25, None, &bands, None);
    assert_eq!(
        (cells[1], cells[2], cells[4]),
        (bgr(LIT), bgr(OFF), bgr(OFF))
    );
    assert_eq!((cells[5], cells[7]), (bgr(dim_red), bgr(dim_red)));
    // Lit, a cell is the band's lit colour as it always was.
    let cells = bank(1.0, None, &bands, None);
    assert_eq!(
        (cells[4], cells[5], cells[7]),
        (bgr(LIT), bgr(DANGER), bgr(DANGER))
    );
    // An accent cell's own unlit colour still shows through the band.
    let cells = bank(0.0, every(2, 0, Some(DIM)), &bands, None);
    assert_eq!((cells[6], cells[7]), (bgr(DIM), bgr(dim_red)));
}
