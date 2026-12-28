// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the segment rule and the damage a moving reading reports.

use super::*;
use crate::Rect;

/// A dial cut into twelve, as an instrument actually is.
fn dial(segments: u32) -> Kind {
    Kind::Arc {
        start: 0,
        end: 270,
        value: 0.0,
        thickness: 8,
        fill: Color::WHITE,
        track: Color::BLACK,
        zones: Vec::new(),
        segments,
        gap: 2,
        cursor: None,
        cursor_size: 0,
        lights: Lights::Bar,
    }
}

#[test]
fn a_segmented_dial_reports_damage_whenever_it_lights_a_different_number() {
    // If the renderer would draw a reading differently, damage has to be
    // reported for it. Walked across the whole range because the two can
    // only disagree at a segment boundary, which a hand-picked pair misses.
    const SEGMENTS: u32 = 12;
    let arc = dial(SEGMENTS);
    let at = crate::Rect::new(0, 0, 100, 100);
    let mut out = [crate::Rect::ZERO; MAX_READING_RECTS];

    let steps = 400;
    for i in 0..steps {
        let old = i as f32 / steps as f32;
        let new = (i + 1) as f32 / steps as f32;
        let drawn_differently = lit_segments(old, SEGMENTS) != lit_segments(new, SEGMENTS);
        let marked = arc.reading_damage(at, old, new, &mut out) > 0;
        assert_eq!(
            drawn_differently,
            marked,
            "{old} -> {new}: the dial lights {} then {} segments",
            lit_segments(old, SEGMENTS),
            lit_segments(new, SEGMENTS),
        );
    }
}

#[test]
fn a_smooth_dial_still_reports_every_move() {
    // `segments: 0` is the default and must not be quantised at all.
    let arc = dial(0);
    let at = crate::Rect::new(0, 0, 100, 100);
    let mut out = [crate::Rect::ZERO; MAX_READING_RECTS];
    assert!(arc.reading_damage(at, 0.500, 0.501, &mut out) > 0);
}

#[test]
fn a_reading_barely_off_zero_lights_its_first_segment() {
    // Ceiling, not rounding.
    assert_eq!(lit_segments(0.0, 12), 0, "nothing is nothing");
    assert_eq!(lit_segments(0.0001, 12), 1, "barely on is on");
    assert_eq!(lit_segments(1.0, 12), 12, "full is full");
    assert_eq!(lit_segments(2.0, 12), 12, "and cannot overfill");
    assert_eq!(lit_segments(-1.0, 12), 0, "nor underfill");
    assert_eq!(lit_segments(f32::NAN, 12), 0, "nonsense reads empty");
    assert_eq!(lit_segments(0.5, 0), 0, "no segments lights none");
}

/// A tachometer-sized bank: forty cells of dashes under a curved envelope.
fn tacho(value: f32, height: f32) -> Kind {
    Kind::SegBar {
        value,
        segments: 40,
        gap: 4,
        fill: Color::WHITE,
        fill_to: Color::WHITE,
        track: Color::rgb(20, 20, 20),
        track_shape: TrackShape::Envelope,
        zones: Vec::new(),
        cursor: None,
        cursor_size: 0,
        lights: Lights::Bar,
        vertical: false,
        profile: (0..40).map(|i| 0.3 + 0.7 * i as f32 / 39.0).collect(),
        height,
        divisions: 34,
        div_gap: 2,
        accent: None,
        edges: Default::default(),
        columns: Default::default(),
    }
}

const TACHO_AT: Rect = Rect::new(100, 100, 1400, 430);

fn area(rects: &[Rect]) -> u64 {
    rects
        .iter()
        .map(|r| u64::from(r.size.w) * u64::from(r.size.h))
        .sum()
}

#[test]
fn a_bank_whose_reading_moves_one_cell_repaints_about_one_cell() {
    // 0.5 lights twenty cells and 0.51 twenty-one. One cell is 1400 / 40 = 35
    // columns of the box's 430 rows, about fifteen thousand pixels, against
    // six hundred thousand for the whole bank.
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    let n = tacho(0.5, 1.0).reading_damage(TACHO_AT, 0.5, 0.51, &mut out);
    assert_eq!(n, 1);
    let cell = 35 * 430;
    assert!(
        area(&out[..n]) <= 3 * cell,
        "{} pixels for one cell of {cell}",
        area(&out[..n])
    );
    assert!(out[0].left() >= 100 + 19 * 35 - 4 && out[0].right() <= 100 + 21 * 35 + 4);
}

#[test]
fn a_height_that_moves_no_dash_repaints_nothing() {
    // Without a curve every cell stands the same height. The box is 430
    // across and a dash with its gap is (430 + 2) / 34 = 12.7, lighting once
    // half of it is covered: at 208.6 and next at 221.3. So 215 to 219 lights
    // nothing new, and 219 to 224 lights one dash more.
    let flat = |height| match tacho(0.5, height) {
        Kind::SegBar {
            value,
            segments,
            gap,
            fill,
            fill_to,
            track,
            track_shape,
            zones,
            cursor,
            cursor_size,
            lights,
            vertical,
            height,
            divisions,
            div_gap,
            ..
        } => Kind::SegBar {
            value,
            segments,
            gap,
            fill,
            fill_to,
            track,
            track_shape,
            zones,
            cursor,
            cursor_size,
            lights,
            vertical,
            profile: Vec::new(),
            height,
            divisions,
            div_gap,
            accent: None,
            edges: Default::default(),
            columns: Default::default(),
        },
        other => other,
    };
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    assert_eq!(flat(0.50).height_damage(TACHO_AT, 0.50, 0.51, &mut out), 0);
    let n = flat(0.51).height_damage(TACHO_AT, 0.51, 0.52, &mut out);
    assert!(n > 0, "a dash more is lit and nothing was marked");
    // One dash of rows, across the twenty lit cells and no further.
    assert!(
        area(&out[..n]) <= 20 * 35 * (13 + 4) + 8 * 4 * 17,
        "{}",
        area(&out[..n])
    );
}

#[test]
fn a_height_that_moves_repaints_only_the_lit_cells_and_the_rows_between() {
    // Half the cells are lit, so nothing right of the middle can change; and
    // a step of a tenth is at most a tenth of the box in any one cell.
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    let n = tacho(0.5, 0.5).height_damage(TACHO_AT, 0.5, 0.6, &mut out);
    assert!(n > 0 && n <= MAX_READING_RECTS);
    for r in &out[..n] {
        assert!(r.right() <= 100 + 20 * 35 + 4, "{r:?} reaches unlit cells");
        assert!(
            r.size.h <= 430 / 10 + 2 * 13 + 4,
            "{r:?} is taller than the change"
        );
    }
    assert!(
        area(&out[..n]) < 1400 * 430 / 8,
        "{} pixels",
        area(&out[..n])
    );
}

#[test]
fn a_kind_with_no_second_axis_repaints_its_whole_rectangle() {
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    let panel = Kind::Panel {
        background: Color::BLACK,
    };
    assert_eq!(panel.height_damage(TACHO_AT, 0.0, 1.0, &mut out), 1);
    assert_eq!(out[0], TACHO_AT);
}

/// The tachometer with its envelope given as a far edge, not a profile.
fn edged(value: f32, height: f32, divisions: u32) -> Kind {
    let mut kind = tacho(value, height);
    if let Kind::SegBar {
        profile,
        edges,
        divisions: cut,
        ..
    } = &mut kind
    {
        profile.clear();
        edges.far = alloc::vec![(0.0, 0.7), (0.5, 0.3), (1.0, 0.0)];
        *cut = divisions;
    }
    kind
}

#[test]
fn a_bank_between_edges_repaints_only_the_dashes_its_height_moved() {
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    let whole = u64::from(TACHO_AT.size.w) * u64::from(TACHO_AT.size.h);
    assert_eq!(
        edged(0.5, 0.5, 34).height_damage(TACHO_AT, 0.5, 0.5, &mut out),
        0
    );
    let n = edged(0.5, 0.5, 34).height_damage(TACHO_AT, 0.5, 0.6, &mut out);
    assert!(n > 0 && n <= MAX_READING_RECTS);
    assert!(
        area(&out[..n]) < whole / 8,
        "{} of {whole}",
        area(&out[..n])
    );
    for r in &out[..n] {
        assert!(r.right() <= 100 + 20 * 35 + 4, "{r:?} reaches unlit cells");
    }
}

#[test]
fn a_solid_bank_between_edges_repaints_the_band_its_slanted_top_crossed() {
    let mut out = [Rect::ZERO; MAX_READING_RECTS];
    let whole = u64::from(TACHO_AT.size.w) * u64::from(TACHO_AT.size.h);
    let n = edged(1.0, 0.5, 0).height_damage(TACHO_AT, 0.5, 0.55, &mut out);
    assert!(n > 0 && n <= MAX_READING_RECTS);
    assert!(
        area(&out[..n]) < whole / 4,
        "{} of {whole}",
        area(&out[..n])
    );
}
