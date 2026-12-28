// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the lamp.

use super::widget_tests::*;
use crate::widget::Kind;
use crate::{Color, Rect};

#[test]
fn an_unlit_led_still_shows_faintly() {
    // A hole where a symbol should be tells the driver nothing. A faint
    // lamp tells them it exists and is currently off.
    let mut s = surf(16, 16);
    draw(
        &mut s,
        &Kind::Led {
            color: Color::rgb(255, 0, 0),
            level: 0.0,
            glow: 0.3,
            off: Color::rgb(76, 0, 0),
            mask: None,
            symbol: None,
            print: Default::default(),
        },
        Rect::new(2, 2, 8, 8),
    );
    assert!(lit(&s, 4, 4), "an unlit lamp drew nothing at all");
}

#[test]
fn a_lit_led_is_brighter_than_an_unlit_one() {
    let mut dark = surf(16, 16);
    let mut bright = surf(16, 16);
    for (s, level) in [(&mut dark, 0.0f32), (&mut bright, 1.0)] {
        draw(
            s,
            &Kind::Led {
                color: Color::rgb(255, 0, 0),
                level,
                glow: 0.2,
                off: Color::rgb(51, 0, 0),
                mask: None,
                symbol: None,
                print: Default::default(),
            },
            Rect::new(0, 0, 8, 8),
        );
    }
    assert!(px(&bright, 2, 2)[2] > px(&dark, 2, 2)[2], "no difference");
}

#[test]
fn a_led_with_no_glow_and_no_level_draws_nothing() {
    let mut s = surf(16, 16);
    draw(
        &mut s,
        &Kind::Led {
            color: Color::WHITE,
            level: 0.0,
            glow: 0.0,
            off: Color::TRANSPARENT,
            mask: None,
            symbol: None,
            print: Default::default(),
        },
        Rect::new(0, 0, 8, 8),
    );
    assert_eq!(count(&s, 16, 16), 0);
}

#[test]
fn a_nan_level_is_treated_as_off_rather_than_drawn_arbitrarily() {
    let mut s = surf(16, 16);
    draw(
        &mut s,
        &Kind::Led {
            color: Color::WHITE,
            level: f32::NAN,
            glow: 0.0,
            off: Color::TRANSPARENT,
            mask: None,
            symbol: None,
            print: Default::default(),
        },
        Rect::new(0, 0, 8, 8),
    );
    assert_eq!(count(&s, 16, 16), 0);
}

#[test]
fn an_unlit_lamp_can_be_paler_than_a_lit_one() {
    // The case scaling the lit colour cannot reach, and the reason `off`
    // exists: a grey lens over an amber bulb is *lighter* when dark, and a
    // multiplier only ever travels towards black.
    let mut s = surf(16, 16);
    draw(
        &mut s,
        &Kind::Led {
            color: Color::rgb(255, 160, 0),
            level: 0.0,
            glow: 0.12,
            off: Color::rgb(190, 190, 190),
            mask: None,
            symbol: None,
            print: Default::default(),
        },
        Rect::new(0, 0, 8, 8),
    );
    assert_eq!(px(&s, 2, 2)[0], 190, "the unlit lamp is not its own colour");
}

#[test]
fn a_lamp_part_way_up_sits_between_its_two_colours() {
    // Half lit is half way along the ramp, not half the lit colour: the
    // unlit colour is where the ramp starts.
    let mut s = surf(16, 16);
    draw(
        &mut s,
        &Kind::Led {
            color: Color::rgb(200, 0, 0),
            level: 0.5,
            glow: 0.0,
            off: Color::rgb(100, 100, 100),
            mask: None,
            symbol: None,
            print: Default::default(),
        },
        Rect::new(0, 0, 8, 8),
    );
    let p = px(&s, 2, 2);
    assert_eq!((p[2], p[1]), (150, 50), "not half way between the two");
}

fn lamp(symbol: Option<crate::widget::Symbol>, mask: Option<Color>) -> Kind {
    Kind::Led {
        color: Color::rgb(255, 0, 0),
        level: 1.0,
        glow: 0.2,
        off: Color::rgb(51, 0, 0),
        symbol,
        mask,
        print: Default::default(),
    }
}

#[test]
fn a_lamp_with_a_symbol_lights_the_symbol_and_leaves_the_rest_of_its_box_alone() {
    let mut s = surf(64, 64);
    let at = Rect::new(0, 0, 60, 60);
    draw(
        &mut s,
        &lamp(Some(crate::widget::Symbol::TurnLeft), None),
        at,
    );
    assert!(lit(&s, 30, 30), "the arrow's shaft");
    assert!(!lit(&s, 2, 2) && !lit(&s, 57, 4), "the corners of the box");
}

#[test]
fn a_masked_lamp_lights_its_whole_box_and_prints_the_symbol_over_it() {
    let mut s = surf(64, 64);
    let at = Rect::new(0, 0, 60, 60);
    let ink = Color::rgb(0, 0, 200);
    draw(
        &mut s,
        &lamp(Some(crate::widget::Symbol::TurnLeft), Some(ink)),
        at,
    );
    assert_eq!(px(&s, 2, 2)[2], 255, "the box is lit to its corner");
    assert_eq!(
        &px(&s, 30, 30)[..3],
        &[200, 0, 0],
        "the symbol is in the mask colour"
    );
    // A mask with no symbol to print is just a lamp.
    let mut plain = surf(64, 64);
    draw(&mut plain, &lamp(None, Some(ink)), at);
    assert_eq!(px(&plain, 30, 30)[2], 255);
}

/// A lamp in a diamond of its own, with whatever else `print` says.
fn diamond(print: crate::widget::symbol::Print) -> Kind {
    let mut kind = lamp(None, None);
    if let Kind::Led { print: own, .. } = &mut kind {
        **own = print;
        own.shape.points = alloc::vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)];
    }
    kind
}

#[test]
fn a_lamp_in_its_own_shape_is_drawn_as_an_outline_when_its_style_says_so() {
    let at = Rect::new(0, 0, 60, 60);
    let mut solid = surf(64, 64);
    draw(&mut solid, &diamond(Default::default()), at);
    assert!(lit(&solid, 30, 30) && lit(&solid, 30, 3));
    let mut hollow = surf(64, 64);
    let print = crate::widget::symbol::Print {
        hollow: true,
        stroke: 4,
        ..Default::default()
    };
    draw(&mut hollow, &diamond(print), at);
    assert!(!lit(&hollow, 30, 30), "the middle is left open");
    assert!(
        lit(&hollow, 30, 3) && lit(&hollow, 3, 30),
        "the line is there"
    );
    assert!(lit(&hollow, 16, 16), "along an edge");
    // No larger than the solid shape, and nothing outside the lamp's box.
    for i in 0..64 {
        assert!(!lit(&hollow, 60, i) && !lit(&hollow, i, 60), "past the box");
    }
    assert!(!lit(&hollow, 8, 8), "outside the diamond");
}

#[test]
fn a_gap_leaves_a_dark_ring_between_a_lamps_border_and_its_lit_body() {
    let at = Rect::new(0, 0, 40, 40);
    let border = Color::rgb(0, 0, 200);
    let ringed = |gap: u32| {
        let mut kind = lamp(None, None);
        if let Kind::Led { print, .. } = &mut kind {
            print.border = Some(border);
            print.stroke = 2;
            print.gap = gap;
        }
        let mut s = surf(48, 48);
        draw(&mut s, &kind, at);
        s
    };
    let s = ringed(3);
    // Along row 20 from the left: two of border, three dark, then the body.
    assert_eq!(&px(&s, 1, 20)[..3], &[200, 0, 0], "the border");
    for x in 2..5 {
        assert!(!lit(&s, x, 20), "column {x} is in the gap");
    }
    assert_eq!(px(&s, 5, 20)[2], 255, "the body starts past the gap");
    assert_eq!(px(&s, 34, 20)[2], 255);
    assert!(!lit(&s, 35, 20) && !lit(&s, 20, 36));
    // With no gap the body is lit out to the border.
    assert_eq!(px(&ringed(0), 2, 20)[2], 255);
}

/// A lamp drawn from the outlines in `parts`, with whatever else `print` says.
fn in_parts(
    parts: &[alloc::vec::Vec<(f32, f32)>],
    print: crate::widget::symbol::Print,
    antialias: bool,
) -> crate::MemorySurface {
    let mut kind = lamp(None, None);
    if let Kind::Led { print: own, .. } = &mut kind {
        **own = print;
        own.shape.points = crate::widget::outline::joined(parts);
        own.parts = parts.iter().map(alloc::vec::Vec::len).collect();
    }
    let mut s = surf(64, 64);
    let at = Rect::new(0, 0, 61, 61);
    let (images, anims, font) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
        font(),
    );
    let res = res(&images, &anims, &font);
    crate::render::draw::draw_kind(&mut s, &kind, at, at, res, antialias);
    s
}

fn square(x: f32, y: f32, side: f32) -> alloc::vec::Vec<(f32, f32)> {
    alloc::vec![(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
}

#[test]
fn a_lamp_drawn_from_several_outlines_lights_each_and_nothing_between_them() {
    // One square top left and one bottom right, a tenth of the box apart
    // each way: the line that joins them in the path runs corner to corner.
    let parts = [square(0.0, 0.0, 0.4), square(0.5, 0.5, 0.4)];
    for antialias in [false, true] {
        let s = in_parts(&parts, Default::default(), antialias);
        assert!(lit(&s, 12, 12) && lit(&s, 42, 42), "both squares");
        let stray: alloc::vec::Vec<(usize, usize)> = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| lit(&s, x, y))
            .filter(|&(x, y)| {
                !((x <= 25 && y <= 25) || (29..=55).contains(&x) && (29..=55).contains(&y))
            })
            .collect();
        assert!(stray.is_empty(), "antialias {antialias}: {stray:?}");
    }
}

#[test]
fn an_outline_inside_another_is_a_hole_in_it() {
    let parts = [square(0.0, 0.0, 1.0), square(0.25, 0.25, 0.5)];
    let s = in_parts(&parts, Default::default(), true);
    assert!(lit(&s, 5, 30) && lit(&s, 55, 30) && lit(&s, 30, 5));
    assert!(!lit(&s, 30, 30), "the inner outline is cut out");
}

#[test]
fn several_outlines_drawn_hollow_are_each_traced_and_not_joined() {
    let parts = [square(0.0, 0.0, 0.4), square(0.5, 0.5, 0.4)];
    let print = crate::widget::symbol::Print {
        hollow: true,
        stroke: 2,
        ..Default::default()
    };
    let s = in_parts(&parts, print, false);
    assert!(lit(&s, 12, 1) && lit(&s, 1, 12), "the first square's sides");
    assert!(
        lit(&s, 42, 30) && lit(&s, 53, 42),
        "the second square's sides"
    );
    assert!(!lit(&s, 12, 12) && !lit(&s, 42, 42), "both are open");
    assert!(!lit(&s, 27, 27), "no line from one to the other");
}
