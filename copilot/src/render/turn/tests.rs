// SPDX-License-Identifier: GPL-3.0-only
//! Tests for drawing a widget turned.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::asset::{AnimTable, ImageTable};
use crate::font::default_font;
use crate::render::{Resources, compose_all};
use crate::scene::{build, parse};
use crate::{MemorySurface, PixelFormat, Size};

/// `children` on black, 100 square, as each pixel's green.
fn drawn(children: &str, aa: bool) -> impl Fn(usize, usize) -> u8 {
    let source = format!(
        r##"{{"width":100,"height":100,"antialias":{aa},"root":{{"type":"panel",
            "rect":[0,0,100,100],"background":"#000000ff","children":[{children}]}}}}"##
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
    move |x, y| s.pixels()[y * s.stride() + x * 4 + 1]
}

/// A block with its left third green and the rest blue.
fn block(turn: &str) -> String {
    format!(
        r##"{{"type":"panel","rect":[20,40,60,20],"background":"#0000ffff"{turn},"children":[
            {{"type":"panel","rect":[0,0,20,20],"background":"#00ff00ff"}}]}}"##
    )
}

fn green(px: &impl Fn(usize, usize) -> u8) -> Vec<(usize, usize)> {
    let all = (0..100).flat_map(|y| (0..100).map(move |x| (x, y)));
    all.filter(|&(x, y)| px(x, y) == 255).collect()
}

#[test]
fn quarter_turns_are_exact_and_take_the_contents_only_when_told_to() {
    for aa in [false, true] {
        let corners = |turn: &str| {
            let on = green(&drawn(&block(turn), aa));
            assert_eq!(on.len(), 400, "{turn}, aa {aa}");
            (on[0], on[399])
        };
        // The left third goes to the top, the right and the foot in turn.
        let contents = |d: i32| format!(r#","rotate":{d},"rotate_contents":true"#);
        assert_eq!(corners(&contents(90)), ((40, 20), (59, 39)));
        assert_eq!(corners(&contents(180)), ((60, 40), (79, 59)));
        assert_eq!(corners(&contents(-90)), ((40, 60), (59, 79)));
        assert_eq!(corners(&contents(360)), ((20, 40), (39, 59)));
        assert_eq!(corners(r#","rotate":90"#), ((20, 40), (39, 59)));
    }
}

#[test]
fn a_turn_keeps_the_size_of_what_it_turns_and_softens_only_its_edge() {
    let bar = r##"{"type":"panel","rect":[20,40,60,20],"background":"#00ff00ff","rotate":30}"##;
    let smooth = drawn(bar, true);
    let hard = drawn(bar, false);
    let all = || (0..100).flat_map(|y| (0..100).map(move |x| (x, y)));
    let area: u32 = all().map(|(x, y)| u32::from(smooth(x, y))).sum::<u32>() / 255;
    assert!((1180..=1220).contains(&area), "{area} of 1200 pixels");
    assert!(all().any(|(x, y)| (1..255).contains(&smooth(x, y))));
    assert!(all().all(|(x, y)| matches!(hard(x, y), 0 | 255)));
    // Clockwise: the right end is low and the left end high.
    assert_eq!((smooth(74, 64), smooth(74, 36)), (255, 0));
    assert_eq!((smooth(25, 36), smooth(25, 64)), (255, 0));
}

#[test]
fn a_haze_turns_with_what_it_comes_off() {
    let px = drawn(
        r##"{"type":"panel","rect":[20,40,60,20],"background":"#00ff00ff","rotate":90,
             "haze":8,"haze_strength":1.0}"##,
        true,
    );
    assert_eq!(px(50, 25), 255);
    assert!((1..255).contains(&px(50, 16)), "above the turned end");
    assert_eq!(px(16, 50), 0, "where the end stood before the turn");
}
