// SPDX-License-Identifier: GPL-3.0-only
//! Light as properties: a haze in its own colour, a haze gathered into a
//! core, and a lamp's wash on what is round it.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose_all};
use copilot::scene::{build_scene, parse};
use copilot::{MemorySurface, PixelFormat, Size};

/// Render one widget on a 200 by 120 black screen.
fn shot(widget: &str) -> MemorySurface {
    let source = format!(r#"{{"width":200,"height":120,"root":{widget}}}"#);
    let scene = build_scene(&parse(&source).expect("parses")).expect("builds");
    let mut s = MemorySurface::new(Size { w: 200, h: 120 }, PixelFormat::Bgrx8888);
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(&mut s, &scene.tree, res);
    s
}

/// Red, green and blue at a pixel.
fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 3] {
    let o = y * s.stride() + x * 4;
    [s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]]
}

/// A red bar 20 tall across the middle, hazed 20 pixels.
fn bar(extra: &str) -> String {
    format!(
        r##"{{"type":"roundrect","rect":[60,50,80,20],"radius":2,"background":"#ff0000ff",
            "haze":20,"haze_strength":1.0{extra}}}"##
    )
}

#[test]
fn a_haze_takes_the_colour_it_is_given_and_is_otherwise_the_widgets_own() {
    let own = px(&shot(&bar("")), 100, 44);
    assert!(own[0] > 40 && own[1] == 0 && own[2] == 0, "{own:?}");
    let blue = px(&shot(&bar(r##","haze_color":"#0000ffff""##)), 100, 44);
    assert!(blue[2] > 40 && blue[0] == 0, "{blue:?}");
    // As strong either way: it is still the bar's light.
    assert!(blue[2].abs_diff(own[0]) <= 2, "{blue:?} against {own:?}");
}

#[test]
fn a_haze_with_a_core_keeps_its_edge_and_loses_most_of_its_tail() {
    let (even, cored) = (shot(&bar("")), shot(&bar(r#","haze_core":0.9"#)));
    let (near, far) = (
        |s: &MemorySurface| u32::from(px(s, 100, 48)[0]),
        |s: &MemorySurface| u32::from(px(s, 100, 36)[0]),
    );
    assert!(
        far(&even) > 12,
        "an even haze reaches this far: {}",
        far(&even)
    );
    assert!(
        far(&cored) * 3 < far(&even),
        "{} of {}",
        far(&cored),
        far(&even)
    );
    assert!(far(&cored) > 0, "the tail is faint, not gone");
    // Against the bar the light is nearly what it was.
    assert!(
        near(&cored) * 10 > near(&even) * 6,
        "{} of {}",
        near(&cored),
        near(&even)
    );
}

fn lamp(extra: &str) -> String {
    format!(
        r##"{{"type":"led","rect":[80,45,40,30],"symbol":"oil","color":"#00ff00ff",
            "off":"#000000ff","spill":60,"spill_strength":0.5{extra}}}"##
    )
}

#[test]
fn a_lamps_wash_reaches_well_past_it_and_goes_out_with_it() {
    let lit = shot(&lamp(r#","level":1.0"#));
    let wash = px(&lit, 50, 60);
    assert!(wash[1] > 4 && wash[0] == 0, "thirty pixels out: {wash:?}");
    assert!(
        px(&lit, 72, 60)[1] > 2 * wash[1],
        "stronger against the lamp"
    );
    assert!(px(&lit, 25, 60)[1] < wash[1], "and fading with distance");
    let out = shot(&lamp(r#","level":0.0"#));
    assert_eq!(px(&out, 50, 60), [0, 0, 0]);
    let half = px(&shot(&lamp(r#","level":0.5"#)), 50, 60)[1];
    assert!(half > 0 && half < wash[1], "{half} of {}", wash[1]);
}

#[test]
fn a_wash_in_its_own_colour_still_follows_the_lamp() {
    let lit = px(
        &shot(&lamp(r##","level":1.0,"spill_color":"#ff0000ff""##)),
        50,
        60,
    );
    assert!(lit[0] > 4 && lit[1] == 0, "{lit:?}");
    let out = px(
        &shot(&lamp(r##","level":0.0,"spill_color":"#ff0000ff""##)),
        50,
        60,
    );
    assert_eq!(out, [0, 0, 0]);
}

#[test]
fn a_dark_window_washes_its_surround_in_the_colour_it_names() {
    let window = r##"{"type":"panel","rect":[80,45,40,30],"background":"#020403ff",
        "spill":40,"spill_strength":0.6,"spill_color":"#00ff00ff"}"##;
    let wash = px(&shot(window), 70, 60);
    assert!(wash[1] > 20 && wash[0] == 0, "{wash:?}");
}
