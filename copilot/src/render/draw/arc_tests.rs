// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the ring gauge.

use super::widget_tests::*;

use crate::widget::Kind;
use crate::{Color, Rect};

fn ring(value: f32, thickness: u32) -> Kind {
    Kind::Arc {
        start: 0,
        end: 360,
        value,
        thickness,
        fill: Color::WHITE,
        track: Color::TRANSPARENT,
        zones: alloc::vec::Vec::new(),
        segments: 0,
        gap: 0,
        cursor: None,
        cursor_size: 0,
        lights: crate::widget::Lights::Bar,
    }
}

#[test]
fn a_full_ring_is_hollow() {
    // The thing that makes it a ring and not a disc.
    let mut s = surf64();
    draw64(&mut s, &ring(1.0, 6), Rect::new(0, 0, 60, 60));
    assert!(!lit64(&s, 30, 30), "the centre should be clear");
    assert!(lit64(&s, 30, 1), "the top of the ring should be drawn");
}

#[test]
fn a_full_ring_has_no_gaps_around_its_circumference() {
    // Stepping the angle too coarsely leaves a dotted ring, which looks
    // like a rendering fault rather than a design choice.
    let mut s = surf64();
    draw64(&mut s, &ring(1.0, 4), Rect::new(0, 0, 60, 60));
    let mut found = 0;
    for deg in 0..360 {
        let a = (deg as f64).to_radians();
        let r = 27.0;
        let x = (30.0 + r * a.sin()) as usize;
        let y = (30.0 - r * a.cos()) as usize;
        // Accept a hit within one pixel: the ring has thickness, and
        // exact float positions will not land on the same pixel.
        if (x.saturating_sub(1)..=x + 1)
            .any(|px| (y.saturating_sub(1)..=y + 1).any(|py| lit64(&s, px.min(63), py.min(63))))
        {
            found += 1;
        }
    }
    assert!(found > 340, "only {found} of 360 directions had ink");
}

#[test]
fn a_half_filled_arc_paints_about_half() {
    let mut full = surf64();
    let mut half = surf64();
    draw64(&mut full, &ring(1.0, 6), Rect::new(0, 0, 60, 60));
    draw64(&mut half, &ring(0.5, 6), Rect::new(0, 0, 60, 60));
    let (f, h) = (count64(&full), count64(&half));
    assert!(
        h > f / 3 && h < f * 2 / 3,
        "half drew {h} against a full {f}"
    );
}

#[test]
fn an_empty_arc_with_no_track_draws_nothing() {
    let mut s = surf64();
    draw64(&mut s, &ring(0.0, 6), Rect::new(0, 0, 60, 60));
    // Step zero is still drawn as the first lit step, so allow a few.
    assert!(count64(&s) < 20, "an empty arc drew {}", count64(&s));
}

#[test]
fn a_track_paints_the_unfilled_remainder() {
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Arc {
            start: 0,
            end: 360,
            value: 0.0,
            thickness: 6,
            fill: Color::WHITE,
            track: Color::rgb(0, 0, 255),
            zones: alloc::vec::Vec::new(),
            segments: 0,
            gap: 0,
            cursor: None,
            cursor_size: 0,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 60, 60),
    );
    assert!(count64(&s) > 200, "the track was not drawn");
}

#[test]
fn a_thicker_ring_uses_more_pixels() {
    let mut thin = surf64();
    let mut thick = surf64();
    draw64(&mut thin, &ring(1.0, 2), Rect::new(0, 0, 60, 60));
    draw64(&mut thick, &ring(1.0, 10), Rect::new(0, 0, 60, 60));
    assert!(count64(&thick) > count64(&thin) * 2);
}

#[test]
fn a_degenerate_arc_draws_nothing_rather_than_panicking() {
    let mut s = surf64();
    for at in [
        Rect::new(0, 0, 0, 0),
        Rect::new(0, 0, 1, 1),
        Rect::new(-100, -100, 4, 4),
    ] {
        draw64(&mut s, &ring(1.0, 4), at);
    }
    assert_eq!(count64(&s), 0, "a ring with no room for a hole drew");
    draw64(
        &mut s,
        &Kind::Arc {
            start: i32::MAX / 2,
            end: i32::MIN / 2,
            value: 0.5,
            thickness: 9999,
            fill: Color::WHITE,
            track: Color::TRANSPARENT,
            zones: alloc::vec::Vec::new(),
            segments: 0,
            gap: 0,
            cursor: None,
            cursor_size: 0,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 60, 60),
    );
}

#[test]
fn zero_starts_at_twelve_oclock() {
    // A dial that starts somewhere other than where the scene says is the
    // hardest kind of layout bug to see, because everything is still round.
    let mut s = surf64();
    draw64(
        &mut s,
        &Kind::Arc {
            start: 0,
            end: 20,
            value: 1.0,
            thickness: 6,
            fill: Color::WHITE,
            track: Color::TRANSPARENT,
            zones: alloc::vec::Vec::new(),
            segments: 0,
            gap: 0,
            cursor: None,
            cursor_size: 0,
            lights: crate::widget::Lights::Bar,
        },
        Rect::new(0, 0, 60, 60),
    );
    assert!(
        lit64(&s, 30, 2),
        "a short sweep from 0 should be at the top"
    );
    assert!(!lit64(&s, 2, 30), "nothing should be at nine o'clock");
}

#[test]
fn an_unlit_segment_inside_a_band_takes_the_bands_unlit_colour() {
    let (own, dim) = (Color::rgb(0, 0, 255), Color::rgb(70, 0, 0));
    let dial = |value: f32| Kind::Arc {
        start: 0,
        end: 360,
        value,
        thickness: 10,
        fill: Color::WHITE,
        track: own,
        zones: alloc::vec![crate::widget::Zone {
            at: 0.5,
            color: Color::rgb(255, 0, 0),
            cursor: None,
            track: Some(dim),
        }],
        segments: 8,
        gap: 6,
        cursor: None,
        cursor_size: 0,
        lights: crate::widget::Lights::Bar,
    };
    let mut s = surf64();
    draw64(&mut s, &dial(0.0), Rect::new(0, 0, 60, 60));
    // A band is where a segment ends, so the fourth of eight is in it:
    // three segments in the dial's own unlit colour and five in the band's.
    // Counted as the surface holds them: blue, green, red.
    let (plain, banded) = (pixels_of(&s, [255, 0, 0]), pixels_of(&s, [0, 0, 70]));
    assert!(plain > 0 && banded > 0);
    assert!(
        (banded * 3).abs_diff(plain * 5) < plain,
        "{plain} own, {banded} in the band"
    );
    // Lit, the band's segments are its lit colour and none of its unlit one.
    let mut s = surf64();
    draw64(&mut s, &dial(1.0), Rect::new(0, 0, 60, 60));
    assert_eq!(pixels_of(&s, [0, 0, 70]), 0);
    assert!(pixels_of(&s, [0, 0, 255]) > 0);
}
