// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the cross-fade.

use super::tests_support::*;
use super::*;
use crate::{Color, MemorySurface, PixelFormat, Size};

/// Halfway through a fade, is this pixel a blend of the two?
fn blended(s: &MemorySurface, x: usize, y: usize) -> bool {
    let o = y * s.stride() + x * 4;
    let (b, r) = (s.pixels()[o], s.pixels()[o + 2]);
    b > 20 && r > 20
}

#[test]
fn a_board_with_a_second_buffer_actually_blends() {
    let mut s =
        MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888).with_scratch_buffer();
    run_into(&mut s, Transition::CrossFade, 0.5);
    assert!(
        blended(&s, 10, 5),
        "halfway through a fade neither scene should be pure"
    );
}

#[test]
fn a_board_without_one_cuts_instead_of_fading() {
    // The whole of what not implementing `with_scratch` costs.
    let mut s = MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888);
    run_into(&mut s, Transition::CrossFade, 0.5);
    assert!(!blended(&s, 10, 5), "it blended without a second buffer");
    assert!(
        is_red_at(&s, 10, 5),
        "a cut shows the old scene until the end"
    );
}

#[test]
fn a_fade_still_starts_on_the_old_scene_and_ends_on_the_new() {
    for scratch in [false, true] {
        let mut s = MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888);
        if scratch {
            s = s.with_scratch_buffer();
        }
        run_into(&mut s, Transition::CrossFade, 0.0);
        assert!(is_red_at(&s, 10, 5), "scratch={scratch} at t=0");

        let mut s = MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888);
        if scratch {
            s = s.with_scratch_buffer();
        }
        run_into(&mut s, Transition::CrossFade, 1.0);
        assert!(is_blue_at(&s, 10, 5), "scratch={scratch} at t=1");
    }
}

#[test]
fn the_scratch_buffer_survives_being_used_twice() {
    // It is lent out and handed back, so a second frame must still fade.
    let mut s =
        MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888).with_scratch_buffer();
    run_into(&mut s, Transition::CrossFade, 0.5);
    run_into(&mut s, Transition::CrossFade, 0.5);
    assert!(blended(&s, 10, 5));
    assert!(
        s.caps().contains(Caps::SCRATCH),
        "the buffer was not returned"
    );
}

#[test]
fn a_rig_can_name_a_cross_fade() {
    assert_eq!(Transition::parse("crossfade"), Some(Transition::CrossFade));
    assert_eq!(Transition::parse("crossfade-left"), None);
}

#[test]
fn a_transparent_pixel_in_the_outgoing_scene_does_not_darken_the_new_one() {
    // The scratch starts transparent, so a scene that does not cover its
    // display must not blend black over what is underneath.
    let mut s =
        MemorySurface::new(Size { w: 20, h: 10 }, PixelFormat::Bgrx8888).with_scratch_buffer();
    let font = crate::font::default_font();
    let (images, anims) = (
        crate::asset::ImageTable::new(),
        crate::asset::AnimTable::new(),
    );
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    // An outgoing scene that paints nothing has nothing to fade out, so
    // half way through the incoming one is all there is to see.
    transition(
        &mut s,
        &solid(Color::TRANSPARENT, 20, 10),
        res,
        &solid(BLUE, 20, 10),
        res,
        Transition::CrossFade,
        0.5,
    );
    assert!(
        is_blue_at(&s, 10, 5),
        "an unpainted pixel was blended over the new scene as black"
    );
}
