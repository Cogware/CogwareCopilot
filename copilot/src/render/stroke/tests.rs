// SPDX-License-Identifier: GPL-3.0-only
//! Tests for dashed and curved lines and the line round a shape, each
//! rendered from a scene as written.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::render::{Resources, compose_all};
use crate::scene::{build, parse};
use crate::{MemorySurface, PixelFormat, Size};

/// The red, green and blue of each pixel of a scene 100 square holding
/// `child` on black.
fn drawn(child: &str, aa: bool) -> impl Fn(usize, usize) -> [u8; 3] + use<> {
    let source = format!(
        r##"{{"width":100,"height":100,"antialias":{aa},"root":{{"type":"panel",
            "rect":[0,0,100,100],"background":"#000000ff","children":[{child}]}}}}"##
    );
    let tree = build(&parse(&source).expect("parses")).expect("builds");
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let mut s = MemorySurface::new(Size { w: 100, h: 100 }, PixelFormat::Bgrx8888);
    compose_all(&mut s, &tree, res);
    move |x, y| {
        let o = y * s.stride() + x * 4;
        [s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]]
    }
}

/// The lengths of the runs of lit and dark pixels along row `y`.
fn runs(px: &impl Fn(usize, usize) -> [u8; 3], y: usize) -> Vec<(bool, usize)> {
    let mut out: Vec<(bool, usize)> = Vec::new();
    for x in 0..100 {
        let lit = px(x, y)[1] > 127;
        match out.last_mut() {
            Some((was, n)) if *was == lit => *n += 1,
            _ => out.push((lit, 1)),
        }
    }
    out
}

fn line(more: &str) -> String {
    format!(
        r##"{{"type":"line","rect":[10,40,81,21],"width":6,"color":"#00ff00ff",
            "points":[[0,0.5],[1,0.5]]{more}}}"##
    )
}

#[test]
fn dashes_and_gaps_are_as_long_as_they_say_with_square_ends() {
    for aa in [false, true] {
        let px = drawn(&line(r#","dash":12,"dash_gap":5"#), aa);
        for y in [49, 50, 51] {
            let along = runs(&px, y);
            assert!(!along[0].0);
            // Four and more whole dashes in 80 pixels, then what is left.
            for pair in along[1..9].chunks(2) {
                assert_eq!(pair, [(true, 12), (false, 5)], "aa {aa}, row {y}");
            }
        }
    }
    // With no gap of its own a dash leaves as much as it draws.
    let even = runs(&drawn(&line(r#","dash":10"#), true), 50);
    assert_eq!(
        even[1..5],
        [(true, 10), (false, 10), (true, 10), (false, 10)]
    );
}

#[test]
fn a_line_with_no_dash_or_no_gap_is_unbroken() {
    for more in ["", r#","dash":0"#, r#","dash":9,"dash_gap":0"#] {
        let along = runs(&drawn(&line(more), true), 50);
        assert_eq!(along.len(), 3, "{more}: {along:?}");
    }
}

#[test]
fn a_dash_goes_round_a_corner_and_the_count_goes_on_past_it() {
    let px = drawn(
        r##"{"type":"line","rect":[10,10,61,61],"width":4,"color":"#00ff00ff",
            "points":[[0,0],[1,0],[1,1]],"dash":40,"dash_gap":10}"##,
        true,
    );
    // From 50 to 90 along: the last ten of the top and thirty of the side.
    assert_eq!(px(55, 10)[1], 0, "the gap before it");
    assert!(px(65, 10)[1] > 200 && px(70, 11)[1] > 200 && px(70, 38)[1] > 200);
    assert_eq!(px(70, 45)[1], 0, "the gap after it");
    assert!(px(70, 55)[1] > 200, "and the dash after that");
}

#[test]
fn a_smooth_line_goes_through_its_points_and_bows_between_them() {
    let shape = |more: &str| {
        drawn(
            &format!(
                r##"{{"type":"line","rect":[10,10,81,81],"width":3,"color":"#00ff00ff",
                    "points":[[0,1],[0.5,0],[1,1]]{more}}}"##
            ),
            true,
        )
    };
    let (sharp, smooth) = (shape(""), shape(r#","smooth":true"#));
    for (x, y) in [(10, 90), (50, 10), (90, 90)] {
        assert!(smooth(x, y)[1] > 60, "misses the point at {x},{y}");
    }
    // Round the top the curve is broad where the corner is a spike.
    let width = |px: &dyn Fn(usize, usize) -> [u8; 3]| {
        let lit: Vec<usize> = (0..100).filter(|&x| px(x, 16)[1] > 60).collect();
        lit[lit.len() - 1] - lit[0]
    };
    assert!(width(&smooth) > width(&sharp) + 6);
}

#[test]
fn points_set_unevenly_or_on_top_of_each_other_do_not_throw_the_curve_about() {
    use crate::render::corner::curved;
    let points: [(f32, f32); 6] = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 0.0),
        (100.0, 0.0),
        (101.0, 0.0),
        (200.0, 0.0),
    ];
    for closed in [false, true] {
        for leg in 0..5 {
            for k in 0..=10 {
                let at = curved(|i| points[i], 6, closed, leg, k as f32 / 10.0);
                let (from, to) = (points[leg].0, points[leg + 1].0);
                assert!(at.0.is_finite() && at.1.abs() < 1.0e-3);
                assert!(
                    closed || (from - 0.01..=to + 0.01).contains(&at.0),
                    "leg {leg} at {k}: {at:?}"
                );
            }
        }
    }
}

const PLATE: &str = r##""type":"polygon","rect":[20,20,61,61],"color":"#0000ffff""##;

#[test]
fn a_polygon_carries_a_line_round_it_centred_on_its_edge() {
    for aa in [false, true] {
        let px = drawn(
            &format!(
                r##"{{{PLATE},"points":[[0,0],[1,0],[1,1],[0,1]],"stroke":"#00ff00ff","width":6}}"##
            ),
            aa,
        );
        assert_eq!(px(50, 50), [0, 0, 255], "the plate");
        for (x, y) in [(18, 50), (21, 50), (50, 18), (50, 21), (78, 50), (81, 50)] {
            assert_eq!(px(x, y), [0, 255, 0], "aa {aa}, the line at {x},{y}");
        }
        assert_eq!((px(15, 50), px(25, 50)), ([0; 3], [0, 0, 255]));
    }
    // Without a colour there is no line, whatever its width.
    let bare = drawn(
        &format!(r#"{{{PLATE},"points":[[0,0],[1,0],[1,1],[0,1]],"width":6}}"#),
        true,
    );
    assert_eq!((bare(18, 50), bare(21, 50)), ([0; 3], [0, 0, 255]));
}

#[test]
fn a_smooth_polygon_is_round_and_what_it_clips_and_its_line_follow_it() {
    let diamond = |more: &str| {
        drawn(
            &format!(r#"{{{PLATE},"points":[[0.5,0],[1,0.5],[0.5,1],[0,0.5]]{more}}}"#),
            false,
        )
    };
    let (sharp, smooth) = (diamond(""), diamond(r#","smooth":true"#));
    // Out past the middle of the diamond's side, inside the circle.
    assert_eq!((sharp(32, 32), smooth(32, 32)), ([0; 3], [0, 0, 255]));
    let held = diamond(
        r##","smooth":true,"clip":true,"children":[
            {"type":"panel","rect":[0,0,61,61],"background":"#ff0000ff"}]"##,
    );
    for y in 0..100 {
        for x in 0..100 {
            assert_eq!(held(x, y)[0] > 0, smooth(x, y)[2] > 0, "at {x},{y}");
        }
    }
    let edged = diamond(r##","smooth":true,"stroke":"#00ff00ff","width":4"##);
    assert_eq!(edged(30, 30)[1], 255, "the line is on the curve");
}

#[test]
fn a_path_with_more_points_than_there_is_room_for_is_drawn_plain() {
    let points: Vec<String> = (0..400)
        .map(|i| format!("[{},0.5]", i as f32 / 399.0))
        .collect();
    let px = drawn(
        &format!(
            r##"{{"type":"line","rect":[10,40,81,21],"width":6,"color":"#00ff00ff","dash":8,
                "points":[{}]}}"##,
            points.join(",")
        ),
        true,
    );
    assert!((12..88).all(|x| px(x, 50)[1] > 200));
}

#[test]
fn the_line_round_a_plate_lies_over_what_the_plate_holds() {
    for more in [
        "",
        r#","clip":true"#,
        r#","rotate":90,"rotate_contents":true"#,
    ] {
        let px = drawn(
            &format!(
                r##"{{{PLATE},"points":[[0,0],[1,0],[1,1],[0,1]],"stroke":"#00ff00ff","width":6{more},
                    "children":[{{"type":"panel","rect":[0,0,61,61],"background":"#ff0000ff"}}]}}"##
            ),
            false,
        );
        assert_eq!(
            (px(50, 21), px(50, 50)),
            ([0, 255, 0], [255, 0, 0]),
            "{more}"
        );
    }
}
