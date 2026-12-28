// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the gauge kinds: rate readout, chart, bands, dial, bank and lamp.

use super::*;

#[test]
fn a_rate_readout_builds_without_a_text_and_takes_the_usual_suffix() {
    // No "text": the first measurement replaces whatever is there, so a
    // scene must not be made to invent a value that cannot survive.
    let src = r#"{"type":"fps","rect":[0,0,120,16]}"#;
    match top(&go(&doc(src)).expect("a rate readout must build")).kind {
        Kind::Fps {
            ref suffix,
            scale,
            ref text,
            ..
        } => {
            assert_eq!(suffix, " fps");
            assert_eq!(scale, 1);
            assert!(
                !text.is_empty(),
                "something must be drawn before the first measurement"
            );
        }
        ref other => panic!("expected a rate readout, got {other:?}"),
    }
}

#[test]
fn a_rate_readout_takes_the_suffix_and_alignment_a_scene_gives_it() {
    let src = r#"{"type":"fps","rect":[0,0,120,16],"suffix":"","align":"right","scale":3}"#;
    match top(&go(&doc(src)).expect("a rate readout must build")).kind {
        Kind::Fps {
            ref suffix,
            align,
            scale,
            ..
        } => {
            assert_eq!(suffix, "", "an empty suffix must survive, not fall back");
            assert_eq!(align, Align::Right);
            assert_eq!(scale, 3);
        }
        ref other => panic!("expected a rate readout, got {other:?}"),
    }
}

#[test]
fn a_chart_holds_the_series_it_was_given_unless_it_asks_to_track() {
    let src = r#"{"type":"chart","rect":[0,0,10,10],"values":[0.1,0.2]}"#;
    match top(&go(&doc(src)).expect("a chart must build")).kind {
        Kind::Chart {
            history,
            fade_to,
            newest,
            ..
        } => {
            assert_eq!(history, 0);
            assert_eq!(fade_to, None);
            assert_eq!(newest, Newest::Right);
        }
        ref other => panic!("expected a chart, got {other:?}"),
    }
}

#[test]
fn a_tracking_chart_reserves_the_window_it_asked_for() {
    // So a reading arriving on a bare-metal target never reallocates.
    let src = r#"{"type":"chart","rect":[0,0,10,10],"history":64}"#;
    match top(&go(&doc(src)).expect("a chart must build")).kind {
        Kind::Chart {
            history,
            ref values,
            ..
        } => {
            assert_eq!(history, 64);
            assert!(values.capacity() > 64, "the window was not reserved");
        }
        ref other => panic!("expected a chart, got {other:?}"),
    }
}

#[test]
fn a_charts_bands_leave_its_area_alone_unless_told_otherwise() {
    // The area is a dark version of the line, and a band that brightened
    // it would read as the chart changing rather than the reading
    // crossing.
    let src = r##"{"type":"chart","rect":[0,0,10,10],"fill":"#102030",
                       "warn":0.5,"warn_stroke":"#ffffff"}"##;
    match top(&go(&doc(src)).expect("a chart must build")).kind {
        Kind::Chart {
            fill, warn_fill, ..
        } => {
            assert_eq!(fill, Color::rgb(0x10, 0x20, 0x30));
            assert_eq!(warn_fill, fill);
        }
        ref other => panic!("expected a chart, got {other:?}"),
    }
}

#[test]
fn a_newest_end_nobody_has_heard_of_stops_the_scene_building() {
    let src = r#"{"type":"chart","rect":[0,0,10,10],"newest":"middle"}"#;
    assert!(matches!(
        go(&doc(src)),
        Err(BuildError::BadField { field: "newest" })
    ));
}

/// The bands a gauge built from `src` carries.
fn bands(src: &str) -> alloc::vec::Vec<Zone> {
    match top(&go(&doc(src)).expect("a gauge must build")).kind {
        Kind::Bar { ref zones, .. }
        | Kind::Arc { ref zones, .. }
        | Kind::SegBar { ref zones, .. } => zones.clone(),
        ref other => panic!("expected a gauge, got {other:?}"),
    }
}

#[test]
fn a_gauge_can_carry_as_many_bands_as_its_instrument_has() {
    // Dangerous low, caution low, normal, caution high, dangerous high:
    // the shape an oil pressure gauge wants and two thresholds cannot say.
    let src = r##"{"type":"bar","rect":[0,0,10,10],"zones":[
            {"at":0.00,"color":"#f85149"},
            {"at":0.15,"color":"#d29922"},
            {"at":0.30,"color":"#3fb950"},
            {"at":0.80,"color":"#d29922"},
            {"at":0.92,"color":"#f85149"}]}"##;
    let z = bands(src);
    assert_eq!(z.len(), 5);
    assert_eq!(z[0].at, 0.0);
    assert_eq!(z[4].color, Color::rgb(248, 81, 73));
}

#[test]
fn a_band_can_say_what_the_marker_looks_like_inside_it() {
    let src = r##"{"type":"segbar","rect":[0,0,10,10],"zones":[
            {"at":0.9,"color":"#f85149","cursor":"#ffaaa5"}]}"##;
    let z = bands(src);
    assert_eq!(z[0].cursor, Some(Color::rgb(255, 170, 165)));
    assert_eq!(z[0].mark(), Color::rgb(255, 170, 165));
}

#[test]
fn a_band_can_say_what_an_unlit_cell_looks_like_inside_it() {
    let src = r##"{"type":"segbar","rect":[0,0,10,10],"zones":[
            {"at":0.5,"color":"#d29922"},
            {"at":0.9,"color":"#f85149","track":"#3a0c0a"}]}"##;
    let z = bands(src);
    assert_eq!(
        (z[0].track, z[1].track),
        (None, Some(Color::rgb(58, 12, 10)))
    );
    let dark = Color::rgb(1, 2, 3);
    assert_eq!(Zone::unlit(&z, 0.2, dark), dark, "below every band");
    assert_eq!(Zone::unlit(&z, 0.6, dark), dark, "in a band with none");
    assert_eq!(Zone::unlit(&z, 0.95, dark), Color::rgb(58, 12, 10));

    let bad = r##"{"type":"segbar","rect":[0,0,10,10],"zones":[
            {"at":0.9,"color":"#f85149","track":"dim red"}]}"##;
    assert_eq!(
        go(&doc(bad)).unwrap_err(),
        BuildError::BadColor { field: "zones" }
    );
}

#[test]
fn a_band_with_no_marker_colour_marks_in_its_own() {
    let src = r##"{"type":"segbar","rect":[0,0,10,10],"zones":[
            {"at":0.9,"color":"#f85149"}]}"##;
    let z = bands(src);
    assert_eq!(z[0].cursor, None);
    assert_eq!(z[0].mark(), z[0].color);
}

#[test]
fn bands_are_held_in_order_however_they_were_written() {
    // A renderer walks them up the scale and stops at the first one the
    // reading has not reached, so a list written out of order has to be
    // put right here rather than drawing something nobody would predict.
    let src = r##"{"type":"arc","rect":[0,0,10,10],"zones":[
            {"at":0.9,"color":"#ff0000"},
            {"at":0.1,"color":"#00ff00"}]}"##;
    let z = bands(src);
    assert_eq!((z[0].at, z[1].at), (0.1, 0.9), "left out of order");
    assert_eq!(z[0].color, Color::rgb(0, 255, 0), "a band lost its colour");
}

#[test]
fn the_old_thresholds_still_describe_the_two_bands_they_always_did() {
    // Every scene written before `zones` existed says `warn` and
    // `danger`, and has to keep drawing what it drew.
    let src = r##"{"type":"segbar","rect":[0,0,10,10],
                       "warn":0.7,"danger":0.9}"##;
    let z = bands(src);
    assert_eq!(z.len(), 2);
    assert_eq!((z[0].at, z[1].at), (0.7, 0.9));
}

#[test]
fn a_threshold_above_the_scale_is_a_band_that_is_switched_off() {
    // The default, so a gauge that never asked for a redline does not get
    // one on its last cell.
    let src = r#"{"type":"segbar","rect":[0,0,10,10]}"#;
    assert!(bands(src).is_empty());
}

#[test]
fn a_band_with_no_colour_stops_the_scene_building() {
    let src = r#"{"type":"bar","rect":[0,0,10,10],"zones":[{"at":0.5}]}"#;
    assert!(matches!(
        go(&doc(src)),
        Err(BuildError::BadField { field: "zones" })
    ));
}

#[test]
fn a_dial_is_a_smooth_ring_unless_it_asks_to_be_cut() {
    let src = r#"{"type":"arc","rect":[0,0,10,10]}"#;
    match top(&go(&doc(src)).expect("a dial must build")).kind {
        Kind::Arc {
            segments, cursor, ..
        } => {
            assert_eq!(segments, 0);
            assert_eq!(cursor, None);
        }
        ref other => panic!("expected a dial, got {other:?}"),
    }
}

#[test]
fn a_dial_can_be_cut_into_segments_and_marked() {
    let src = r##"{"type":"arc","rect":[0,0,10,10],"segments":24,"gap":3,
                       "cursor":"#ffffff","lights":"all"}"##;
    match top(&go(&doc(src)).expect("a dial must build")).kind {
        Kind::Arc {
            segments,
            gap,
            cursor,
            lights,
            ..
        } => {
            assert_eq!((segments, gap), (24, 3));
            assert_eq!(cursor, Some(Color::WHITE));
            assert_eq!(lights, Lights::All);
        }
        ref other => panic!("expected a dial, got {other:?}"),
    }
}

#[test]
fn a_bank_fills_to_its_reading_unless_it_says_otherwise() {
    let src = r#"{"type":"segbar","rect":[0,0,10,10]}"#;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { lights, .. } => assert_eq!(lights, Lights::Bar),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_bank_can_light_every_cell_and_let_the_reading_only_mark_one() {
    let src = r#"{"type":"segbar","rect":[0,0,10,10],"lights":"all"}"#;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { lights, .. } => assert_eq!(lights, Lights::All),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_lights_nobody_has_heard_of_stops_the_scene_building() {
    let src = r#"{"type":"segbar","rect":[0,0,10,10],"lights":"every"}"#;
    assert!(matches!(
        go(&doc(src)),
        Err(BuildError::BadField { field: "lights" })
    ));
}

#[test]
fn a_bank_with_no_cursor_has_none_rather_than_its_fill_colour() {
    // Not defaulted to `fill`: on a ramped bank the leading cell's own
    // colour is neither end of the ramp.
    let src = r#"{"type":"segbar","rect":[0,0,10,10]}"#;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { cursor, .. } => assert_eq!(cursor, None),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_bank_can_name_the_colour_of_the_cell_the_reading_stands_on() {
    let src = r##"{"type":"segbar","rect":[0,0,10,10],"cursor":"#ffffff"}"##;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { cursor, .. } => assert_eq!(cursor, Some(Color::WHITE)),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_bank_that_says_nothing_keeps_its_unlit_cells_the_shape_they_were() {
    let src = r#"{"type":"segbar","rect":[0,0,10,10]}"#;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { track_shape, .. } => assert_eq!(track_shape, TrackShape::Lit),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_bank_can_ask_for_boxes_instead() {
    let src = r#"{"type":"segbar","rect":[0,0,10,10],"track_shape":"box"}"#;
    match top(&go(&doc(src)).expect("a bank must build")).kind {
        Kind::SegBar { track_shape, .. } => assert_eq!(track_shape, TrackShape::Box),
        ref other => panic!("expected a bank, got {other:?}"),
    }
}

#[test]
fn a_track_shape_nobody_has_heard_of_stops_the_scene_building() {
    // Rejected rather than defaulted: a misspelt shape that silently drew
    // the old one is a scene whose author is looking for a bug in the
    // renderer.
    let src = r#"{"type":"segbar","rect":[0,0,10,10],"track_shape":"boxes"}"#;
    assert!(matches!(
        go(&doc(src)),
        Err(BuildError::BadField {
            field: "track_shape"
        })
    ));
}

#[test]
fn a_lamp_naming_only_a_glow_is_unlit_at_the_colour_it_always_was() {
    // The compatibility promise: every scene written before `off` existed
    // keeps the exact pixels it had, so the field costs them no edit.
    let off = led_off(r##"{"type":"led","rect":[0,0,10,10],"color":"#ff0000","glow":0.5}"##);
    assert_eq!((off.r, off.g, off.b, off.a), (127, 0, 0, 255));
}

#[test]
fn a_lamp_with_no_glow_is_invisible_when_off_rather_than_black() {
    // Scaling to zero would paint a lamp-shaped hole, which is the one
    // thing an unlit telltale must not leave.
    let off = led_off(r##"{"type":"led","rect":[0,0,10,10],"color":"#ffffff","glow":0}"##);
    assert_eq!(off, Color::TRANSPARENT);
}

#[test]
fn a_named_off_colour_supersedes_the_glow() {
    // The point of the field: an unlit lamp that is paler than a lit one,
    // which no multiplier on the lit colour can reach.
    let off = led_off(
        r##"{"type":"led","rect":[0,0,10,10],"color":"#ffa000","glow":0.5,"off":"#bebebe"}"##,
    );
    assert_eq!((off.r, off.g, off.b), (190, 190, 190));
}
