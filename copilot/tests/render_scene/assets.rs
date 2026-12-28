// SPDX-License-Identifier: GPL-3.0-only
//! Images and animations: decoded, tabled, drawn and played.

use super::*;

const IMAGE_SCENE: &str = include_str!("../../../examples/image.scene");
const CHECKER: &[u8] = include_bytes!("../../../examples/checker.qoi");

/// Stand in for the host: decode the scene's requests into a table.
fn with_images() -> (copilot::widget::Tree, ImageTable) {
    let doc = copilot::scene::parse(IMAGE_SCENE).expect("parse");
    let scene = copilot::scene::build_scene(&doc).expect("build");
    assert_eq!(
        scene.requests,
        ["checker.qoi"],
        "the scene must ask for its asset"
    );

    let mut table = ImageTable::new();
    let (hdr, pixels) = copilot::asset::qoi::decode(CHECKER).expect("decode");
    table.push(copilot::asset::Image::new(hdr.width, hdr.height, pixels).unwrap());
    (scene.tree, table)
}

#[test]
fn a_qoi_file_decodes_to_the_pattern_that_was_encoded() {
    let (hdr, pixels) = copilot::asset::qoi::decode(CHECKER).expect("decode");
    assert_eq!((hdr.width, hdr.height), (8, 8));
    assert_eq!(pixels.len(), 64);
    assert_eq!(pixels[0], Color::rgb(255, 0, 0), "top left is red");
    assert_eq!(pixels[2], Color::rgb(0, 0, 255), "the next square is blue");
}

#[test]
fn an_image_widget_draws_the_decoded_file() {
    let (tree, table) = with_images();
    let mut s = MemorySurface::new(Size { w: 320, h: 160 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &tree, res(&table, &AnimTable::new()));
    // The 8x8 copy sits at 16,16 and its first square is red.
    assert_eq!(px(&s, 16, 16), bgr(Color::rgb(255, 0, 0)));
    assert_eq!(px(&s, 18, 16), bgr(Color::rgb(0, 0, 255)));
}

#[test]
fn a_scaled_image_keeps_its_pattern() {
    // 8x8 blown up to 128x128 is 16x per source pixel; the checker must stay a
    // checker rather than smearing, which is why scaling is nearest-neighbour.
    let (tree, table) = with_images();
    let mut s = MemorySurface::new(Size { w: 320, h: 160 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &tree, res(&table, &AnimTable::new()));
    assert_eq!(px(&s, 48, 16), bgr(Color::rgb(255, 0, 0)));
    assert_eq!(px(&s, 48 + 32, 16), bgr(Color::rgb(0, 0, 255)));
}

#[test]
fn a_missing_image_draws_a_visible_placeholder() {
    // Silence here is the worst outcome: it is indistinguishable from a widget
    // that is working correctly and simply transparent.
    let (tree, table) = with_images();
    let mut s = MemorySurface::new(Size { w: 320, h: 160 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &tree, res(&table, &AnimTable::new()));
    assert_eq!(px(&s, 200, 16), bgr(Color::rgb(255, 0, 255)));
}

const SPIN: &[u8] = include_bytes!("../../../examples/spin.gif");

#[test]
fn a_gif_decodes_to_the_frames_that_were_encoded() {
    // The encoder that produced this file is a separate Python implementation,
    // including its own LZW compressor. A decoder tested only against bytes it
    // helped produce can agree with itself about a wrong reading of the spec.
    let a = copilot::asset::gif::decode(SPIN).expect("decode");
    assert_eq!((a.width, a.height), (8, 8));
    assert_eq!(a.frames.len(), 3);
    for f in &a.frames {
        assert_eq!(f.pixels.len(), 64);
        assert_eq!(f.delay_us, 100_000, "10 centiseconds");
    }
}

#[test]
fn lzw_round_trips_a_solid_frame() {
    let a = copilot::asset::gif::decode(SPIN).expect("decode");
    assert!(
        a.frames[0]
            .pixels
            .iter()
            .all(|p| *p == Color::rgb(255, 0, 0)),
        "frame 0 should be solid red"
    );
    assert!(
        a.frames[1]
            .pixels
            .iter()
            .all(|p| *p == Color::rgb(0, 255, 0)),
        "frame 1 should be solid green"
    );
}

#[test]
fn lzw_round_trips_a_patterned_frame() {
    // A frame with structure exercises the dictionary; a solid fill would pass
    // even with the run-length case working and nothing else.
    let a = copilot::asset::gif::decode(SPIN).expect("decode");
    let f = &a.frames[2];
    assert_eq!(f.pixels[0], Color::rgb(0, 0, 255), "the blue corner");
    assert_eq!(f.pixels[3], Color::rgb(0, 0, 255));
    assert_eq!(f.pixels[4], Color::BLACK, "past the corner");
    assert_eq!(f.pixels[63], Color::BLACK, "far corner");
}

#[test]
fn a_truncated_gif_does_not_panic() {
    for i in 0..SPIN.len() {
        let _ = copilot::asset::gif::decode(&SPIN[..i]);
    }
}

#[test]
fn a_gif_with_a_broken_header_is_rejected() {
    let mut bad = SPIN.to_vec();
    bad[0] = b'X';
    assert_eq!(
        copilot::asset::gif::decode(&bad).unwrap_err(),
        copilot::asset::gif::GifError::BadMagic
    );
}

/// A scene playing the three-frame test GIF.
fn anim_scene() -> (copilot::widget::Tree, AnimTable, copilot::widget::NodeId) {
    let src = r#"{
        "width": 16, "height": 16,
        "anims": ["spin.gif"],
        "root": { "type":"panel", "rect":[0,0,16,16], "children":[
          { "type":"anim", "rect":[0,0,8,8], "anim":0, "name":"spinner" }
        ]}
    }"#;
    let doc = copilot::scene::parse(src).expect("parse");
    let scene = copilot::scene::build_scene(&doc).expect("build");
    assert_eq!(scene.anim_requests, ["spin.gif"]);

    let mut table = AnimTable::new();
    table.push(copilot::asset::gif::decode(SPIN).expect("decode"));
    let id = scene.tree.find("spinner").expect("named node");
    (scene.tree, table, id)
}

fn shown_frame(t: &copilot::widget::Tree, id: copilot::widget::NodeId) -> u32 {
    match t.get(id).unwrap().kind {
        copilot::widget::Kind::Anim { frame, .. } => frame,
        ref k => panic!("expected an anim, got {k:?}"),
    }
}

#[test]
fn an_animation_advances_by_its_own_frame_delays() {
    let (mut tree, table, id) = anim_scene();
    assert_eq!(shown_frame(&tree, id), 0);
    // Each frame is 100ms; half of one is not enough to step.
    copilot::anim::tick_playback(&mut tree, &table, 50_000);
    assert_eq!(shown_frame(&tree, id), 0, "stepped too early");
    copilot::anim::tick_playback(&mut tree, &table, 60_000);
    assert_eq!(shown_frame(&tree, id), 1);
}

#[test]
fn playback_wraps_at_the_end() {
    let (mut tree, table, id) = anim_scene();
    for _ in 0..3 {
        copilot::anim::tick_playback(&mut tree, &table, 100_000);
    }
    assert_eq!(shown_frame(&tree, id), 0, "three frames should wrap to 0");
}

#[test]
fn pausing_stops_the_frame_advancing() {
    let (mut tree, table, id) = anim_scene();
    tree.set_playing(id, false).expect("is an anim");
    copilot::anim::tick_playback(&mut tree, &table, 5_000_000);
    assert_eq!(shown_frame(&tree, id), 0, "a paused animation moved");
}

#[test]
fn seeking_lands_on_the_frame_asked_for() {
    let (mut tree, table, id) = anim_scene();
    tree.seek(id, 2).expect("is an anim");
    assert_eq!(shown_frame(&tree, id), 2);
    // And the leftover time is cleared, so it does not immediately step off.
    copilot::anim::tick_playback(&mut tree, &table, 50_000);
    assert_eq!(shown_frame(&tree, id), 2);
}

#[test]
fn negative_speed_runs_backwards() {
    let (mut tree, table, id) = anim_scene();
    tree.set_speed(id, -1.0).expect("is an anim");
    copilot::anim::tick_playback(&mut tree, &table, 100_000);
    assert_eq!(shown_frame(&tree, id), 2, "should have wrapped backwards");
}

#[test]
fn half_speed_takes_twice_as_long() {
    let (mut tree, table, id) = anim_scene();
    tree.set_speed(id, 0.5).expect("is an anim");
    copilot::anim::tick_playback(&mut tree, &table, 100_000);
    assert_eq!(shown_frame(&tree, id), 0, "half speed stepped too soon");
    copilot::anim::tick_playback(&mut tree, &table, 100_000);
    assert_eq!(shown_frame(&tree, id), 1);
}

#[test]
fn zero_speed_is_a_pause_and_does_not_spin() {
    let (mut tree, table, id) = anim_scene();
    tree.set_speed(id, 0.0).expect("is an anim");
    copilot::anim::tick_playback(&mut tree, &table, 10_000_000);
    assert_eq!(shown_frame(&tree, id), 0);
}

#[test]
fn the_control_api_refuses_widgets_that_are_not_animations() {
    // A caller driving a scene it did not author must be able to tell
    // "paused it" from "there is nothing there to pause".
    let (mut tree, _, _) = anim_scene();
    let root_child = tree.get(copilot::widget::ROOT).unwrap().children[0];
    assert!(tree.set_playing(root_child, false).is_none());
    assert!(tree.seek(root_child, 1).is_none());
    assert!(tree.set_speed(root_child, 2.0).is_none());
}

#[test]
fn playback_marks_damage_so_a_partial_repaint_follows_it() {
    let (mut tree, table, _) = anim_scene();
    tree.clear_damage();
    copilot::anim::tick_playback(&mut tree, &table, 100_000);
    assert_eq!(
        tree.damage().bounds(),
        Some(Rect::new(0, 0, 8, 8)),
        "a stepped frame repaints the spinner and nothing else"
    );
}

#[test]
fn an_animation_widget_draws_its_current_frame() {
    let (mut tree, table, id) = anim_scene();
    let mut s = MemorySurface::new(Size { w: 16, h: 16 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &tree, res(&ImageTable::new(), &table));
    assert_eq!(px(&s, 0, 0), bgr(Color::rgb(255, 0, 0)), "frame 0 is red");

    tree.seek(id, 1).unwrap();
    compose_all(&mut s, &tree, res(&ImageTable::new(), &table));
    assert_eq!(px(&s, 0, 0), bgr(Color::rgb(0, 255, 0)), "frame 1 is green");
}

#[test]
fn the_dials_example_draws_a_pointer_of_every_shape() {
    let doc = copilot::scene::parse(include_str!("../../../examples/dials.scene")).unwrap();
    let scene = copilot::scene::build_scene(&doc).expect("the example builds");
    assert_eq!(scene.requests, ["needle.qoi"]);
    let (header, pixels) =
        copilot::asset::qoi::decode(include_bytes!("../../../examples/needle.qoi")).unwrap();
    let mut images = ImageTable::new();
    images.push(copilot::asset::Image::new(header.width, header.height, pixels).unwrap());
    let anims = AnimTable::new();

    let mut s = MemorySurface::new(Size { w: 1280, h: 400 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &scene.tree, res(&images, &anims));
    // Each dial's pointer in its own colour: the blade, the floating bar,
    // the outline, and the picture's grey counterweight, which is the one
    // part of it wide enough that smoothing leaves its middle untouched.
    for (what, colour) in [
        ("taper", [0xf8, 0x51, 0x49]),
        ("floating", [0x58, 0xa6, 0xff]),
        ("outline", [0xd2, 0x99, 0x22]),
        ("picture", [48, 50, 56]),
    ] {
        assert!(count_of(&s, colour) > 40, "the {what} pointer is missing");
    }
}
