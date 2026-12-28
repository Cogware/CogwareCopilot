// SPDX-License-Identifier: GPL-3.0-only
//! Tests that a segmented bar stays in its box and survives absurd input.

use super::segbar_tests::*;
use super::*;

#[test]
fn a_transparent_track_leaves_the_unlit_cells_unpainted() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        FULL,
        0.2,
        1.0,
        10,
        1,
        LIT,
        LIT,
        Color::TRANSPARENT,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 1, 32), bgr(LIT));
    assert_eq!(px(&s, 60, 32), [0, 0, 0], "the track painted anyway");
}

#[test]
fn a_bargraph_stays_inside_its_box() {
    let mut s = surf();
    let at = Rect::new(10, 10, 21, 21);
    seg_bar(
        &mut s,
        at,
        FULL,
        1.0,
        1.0,
        4,
        3,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(px(&s, 11, 20), bgr(LIT), "the first cell went missing");
    for y in 0..64 {
        for x in 0..64 {
            let inside = (10..31).contains(&x) && (10..31).contains(&y);
            assert!(
                px(&s, x, y) == [0, 0, 0] || inside,
                "drew at ({x}, {y}), outside the box"
            );
        }
    }
}

#[test]
fn a_bargraph_respects_the_clip() {
    let mut s = surf();
    seg_bar(
        &mut s,
        FULL,
        Rect::new(0, 0, 16, 16),
        1.0,
        1.0,
        8,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert_eq!(
        px(&s, 1, 8),
        bgr(LIT),
        "the cell inside the clip went missing"
    );
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                px(&s, x, y) == [0, 0, 0] || (x < 16 && y < 16),
                "drew at ({x}, {y})"
            );
        }
    }
}

#[test]
fn a_partial_repaint_matches_a_full_one() {
    let mut full = surf();
    seg_bar(
        &mut full,
        FULL,
        FULL,
        0.6,
        1.0,
        7,
        2,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 0.7,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 0.9,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    let mut partial = surf();
    for band in [
        Rect::new(0, 0, 21, 64),
        Rect::new(21, 0, 22, 64),
        Rect::new(43, 0, 21, 64),
    ] {
        seg_bar(
            &mut partial,
            FULL,
            band,
            0.6,
            1.0,
            7,
            2,
            LIT,
            LIT,
            OFF,
            TrackShape::Lit,
            &[
                Zone {
                    at: 0.7,
                    color: WARN,
                    cursor: None,
                    track: None,
                },
                Zone {
                    at: 0.9,
                    color: DANGER,
                    cursor: None,
                    track: None,
                },
            ],
            None,
            0,
            Lights::Bar,
            false,
            &[],
            0,
            0,
            false,
        );
    }
    assert_eq!(partial.pixels(), full.pixels());
}

#[test]
fn no_segments_draws_nothing() {
    let mut s = surf();
    plain(&mut s, 1.0, 0, 1);
    assert!((0..64).all(|x| px(&s, x, 32) == [0, 0, 0]));
}

#[test]
fn cells_too_thin_to_be_cells_draw_nothing() {
    // Better blank than a smear: sixty-four pixels cannot hold a hundred
    // cells with gaps, and whatever came out would not be a gauge.
    let mut s = surf();
    plain(&mut s, 1.0, 100, 4);
    assert!((0..64).all(|x| px(&s, x, 32) == [0, 0, 0]));
}

#[test]
fn an_empty_box_draws_nothing() {
    let mut s = surf();
    seg_bar(
        &mut s,
        Rect::new(5, 5, 0, 0),
        FULL,
        1.0,
        1.0,
        4,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert!((0..64).all(|y| (0..64).all(|x| px(&s, x, y) == [0, 0, 0])));
}

#[test]
fn a_wild_reading_is_clamped_rather_than_believed() {
    for bad in [f32::NAN, -5.0, 12.0, f32::INFINITY] {
        let mut s = surf();
        plain(&mut s, bad, 8, 1);
        let seen = runs(&s, 32);
        // Past either end of the scale is that end; not a number is empty.
        let full = bad > 1.0;
        assert_eq!(seen.contains(&bgr(LIT)), full, "{bad} produced {seen:?}");
        assert_eq!(seen.contains(&bgr(OFF)), !full, "{bad} produced {seen:?}");
    }
}

#[test]
fn an_absurd_segment_count_terminates() {
    let mut s = surf();
    seg_bar(
        &mut s,
        Rect::new(0, 0, 64, 64),
        FULL,
        1.0,
        1.0,
        u32::MAX,
        0,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert!(
        (0..64).all(|x| px(&s, x, 32) == [0, 0, 0]),
        "cells far thinner than a pixel drew something"
    );
}

#[test]
fn a_box_at_the_edge_of_the_range_does_not_overflow() {
    let mut s = surf();
    seg_bar(
        &mut s,
        Rect::new(i32::MAX - 8, 0, 64, 64),
        FULL,
        1.0,
        1.0,
        8,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        false,
        &[],
        0,
        0,
        false,
    );
    assert!(
        (0..64).all(|y| (0..64).all(|x| px(&s, x, y) == [0, 0, 0])),
        "a box off the right of the screen drew on it"
    );
    seg_bar(
        &mut s,
        Rect::new(i32::MIN / 2, 0, u32::MAX, 64),
        FULL,
        1.0,
        1.0,
        8,
        1,
        LIT,
        LIT,
        OFF,
        TrackShape::Lit,
        &[
            Zone {
                at: 1.0,
                color: WARN,
                cursor: None,
                track: None,
            },
            Zone {
                at: 1.0,
                color: DANGER,
                cursor: None,
                track: None,
            },
        ],
        None,
        0,
        Lights::Bar,
        true,
        &[],
        0,
        0,
        false,
    );
}
