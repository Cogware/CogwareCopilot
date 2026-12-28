// SPDX-License-Identifier: GPL-3.0-only
//! What a lamp prints besides a built-in symbol: words, a border, outline
//! symbols and a shape of its own, each rendered from a scene as written.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose_all};
use copilot::scene::{build_scene, parse};
use copilot::{MemorySurface, PixelFormat, Size};

const LIT: [u8; 3] = [255, 0, 0];
const OUT: [u8; 3] = [40, 0, 0];
const MASK: [u8; 3] = [0, 0, 255];
const BORDER: [u8; 3] = [0, 255, 0];

/// Render one lamp, 60 by 40 at (10, 10) on an 80 by 60 black screen.
fn lamp(fields: &str) -> MemorySurface {
    let source = format!(
        r##"{{"width":80,"height":60,"root":{{"type":"led","rect":[10,10,60,40],
            "color":"#ff0000ff","off":"#280000ff"{fields}}}}}"##
    );
    let scene = build_scene(&parse(&source).expect("parses")).expect("builds");
    let mut s = MemorySurface::new(Size { w: 80, h: 60 }, PixelFormat::Bgrx8888);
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

fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 3] {
    let o = y * s.stride() + x * 4;
    [s.pixels()[o + 2], s.pixels()[o + 1], s.pixels()[o]]
}

fn count(s: &MemorySurface, colour: [u8; 3]) -> usize {
    (0..60)
        .flat_map(|y| (0..80).map(move |x| (x, y)))
        .filter(|&(x, y)| px(s, x, y) == colour)
        .count()
}

#[test]
fn a_legend_with_no_mask_is_itself_the_lamp() {
    let lit = lamp(r#","legend":"OIL","level":1.0"#);
    assert_eq!(px(&lit, 11, 11), [0, 0, 0], "none of the box is drawn");
    assert!(count(&lit, LIT) > 20, "the letters are lit");
    let out = lamp(r#","legend":"OIL","level":0.0"#);
    assert_eq!(count(&out, LIT), 0);
    assert_eq!(
        count(&out, OUT),
        count(&lit, LIT),
        "the same letters, unlit"
    );
}

#[test]
fn a_legend_over_a_mask_is_printed_on_a_body_that_lights_whole() {
    let s = lamp(r##","legend":"OIL","mask":"#0000ffff","level":1.0"##);
    assert_eq!(px(&s, 11, 11), LIT, "the box lights");
    let letters = count(&s, MASK);
    assert!(letters > 20, "the letters are in the mask's colour");
    assert_eq!(count(&s, LIT) + letters, 60 * 40);
    // Centred: as much ink left of the middle column as right of it, near enough.
    let left = (0..40)
        .filter(|&x| (0..60).any(|y| px(&s, x, y) == MASK))
        .count();
    let right = (40..80)
        .filter(|&x| (0..60).any(|y| px(&s, x, y) == MASK))
        .count();
    assert!(
        left.abs_diff(right) <= 2,
        "{left} columns left, {right} right"
    );
}

#[test]
fn words_go_under_a_symbol_and_both_light_together() {
    let s = lamp(r#","symbol":"oil","legend":"OIL","level":1.0"#);
    let rows: Vec<usize> = (0..60)
        .filter(|&y| (0..80).any(|x| px(&s, x, y) == LIT))
        .collect();
    // The built-in face is seven rows tall, so the words are the last seven
    // rows of the box and the symbol is above them.
    assert_eq!(rows.last(), Some(&49));
    assert!(rows.contains(&43) && rows.iter().any(|&y| y < 40));
    let alone = lamp(r#","symbol":"oil","level":1.0"#);
    assert!(count(&alone, LIT) > 0 && count(&s, LIT) != count(&alone, LIT));
}

#[test]
fn an_outline_symbol_has_the_same_shape_and_less_ink() {
    let solid = lamp(r#","symbol":"turn_left","level":1.0"#);
    let hollow = lamp(r#","symbol":"turn_left","symbol_style":"outline","stroke":2,"level":1.0"#);
    assert!(count(&hollow, LIT) > 40);
    assert!(count(&hollow, LIT) < count(&solid, LIT) / 2);
    // The middle of the arrow's shaft is ink when solid and clear when hollow.
    assert_eq!(px(&solid, 45, 30), LIT);
    assert_eq!(px(&hollow, 45, 30), [0, 0, 0]);
}

#[test]
fn a_border_round_a_symbol_stays_as_it_is_while_the_lamp_goes_out() {
    let fields = r##","symbol":"turn_left","border":"#00ff00ff","stroke":2"##;
    let lit = lamp(&format!(r#"{fields},"level":1.0"#));
    let out = lamp(&format!(r#"{fields},"level":0.0"#));
    assert!(count(&lit, BORDER) > 40);
    assert_eq!(count(&lit, BORDER), count(&out, BORDER));
    assert_eq!(px(&lit, 45, 30), LIT);
    assert_eq!(
        px(&out, 45, 30),
        OUT,
        "the same shape, unlit inside its border"
    );
}

#[test]
fn a_radius_makes_a_round_lamp_and_a_border_frames_it() {
    let s = lamp(r##","radius":20,"border":"#00ff00ff","stroke":2,"level":1.0"##);
    assert_eq!(px(&s, 10, 10), [0, 0, 0], "the corner is cut away");
    assert_eq!(px(&s, 40, 30), LIT);
    assert_eq!(px(&s, 40, 10), BORDER, "the border runs along the top");
    assert_eq!(px(&s, 40, 13), LIT);
}

#[test]
fn points_give_a_lamp_a_shape_of_its_own() {
    // A triangle pointing up: lit in the middle, clear at the top corners.
    let s = lamp(r#","points":[[0.5,0],[1,1],[0,1]],"level":1.0"#);
    assert_eq!(px(&s, 40, 40), LIT);
    assert_eq!(px(&s, 12, 12), [0, 0, 0]);
    assert_eq!(px(&s, 67, 12), [0, 0, 0]);
    let edged = lamp(r##","points":[[0.5,0],[1,1],[0,1]],"border":"#00ff00ff","level":0.0"##);
    assert!(count(&edged, BORDER) > 60, "its border follows the outline");
    assert_eq!(px(&edged, 40, 40), OUT);
}

#[test]
fn a_lamp_with_nothing_printed_is_the_rectangle_it_always_was() {
    let s = lamp(r#","level":1.0"#);
    assert_eq!(count(&s, LIT), 60 * 40);
}

/// The box of the pixels in `colour`: left, top, right and bottom.
fn extent(s: &MemorySurface, colour: [u8; 3]) -> (usize, usize, usize, usize) {
    let all = (0..60).flat_map(|y| (0..80).map(move |x| (x, y)));
    all.filter(|&(x, y)| px(s, x, y) == colour)
        .fold((99, 99, 0, 0), |b, (x, y)| {
            (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))
        })
}

#[test]
fn a_symbol_at_half_scale_is_half_as_large_in_the_same_place() {
    let sized = |scale: &str| {
        let body = r##","symbol":"battery","mask":"#0000ffff","level":1.0"##;
        lamp(&format!("{body}{scale}"))
    };
    let (full, half) = (sized(""), sized(r#","symbol_scale":0.5"#));
    assert_eq!(px(&half, 11, 11), LIT, "the lamp is as large as it was");
    let (a, b) = (extent(&full, MASK), extent(&half, MASK));
    let across = |e: (usize, usize, usize, usize)| (e.2 - e.0 + 1, e.3 - e.1 + 1);
    let (whole, less) = (across(a), across(b));
    assert!(less.0.abs_diff(whole.0 / 2) <= 1 && less.1.abs_diff(whole.1 / 2) <= 1);
    let middle = |e: (usize, usize, usize, usize)| (e.0 + e.2, e.1 + e.3);
    let ((ax, ay), (bx, by)) = (middle(a), middle(b));
    assert!(ax.abs_diff(bx) <= 2 && ay.abs_diff(by) <= 2);
    assert!(sized(r#","symbol_scale":1.0"#).pixels() == full.pixels());
}

#[test]
fn a_line_among_the_outlines_lights_with_them_and_is_not_closed_or_filled() {
    // A square at the left and an open hook at the right.
    let points = r#","points":[[[0,0],[0.3,0],[0.3,0.5],[0,0.5]],
        {"line":[[0.5,0.1],[0.9,0.1],[0.9,0.9]],"width":4}]"#;
    let s = lamp(&format!(r#"{points},"level":1.0"#));
    assert_eq!(px(&s, 18, 18), LIT, "the outline is filled");
    assert_eq!(px(&s, 50, 13), LIT, "along the top of the hook");
    assert_eq!(px(&s, 63, 35), LIT, "down its side");
    assert_eq!(px(&s, 55, 25), [0, 0, 0], "it encloses nothing");
    assert_eq!(px(&s, 30, 45), [0, 0, 0], "the box is not filled");
    let out = lamp(&format!(r#"{points},"level":0.0"#));
    assert_eq!((px(&out, 18, 18), px(&out, 50, 13)), (OUT, OUT));

    // Lines alone are the whole lamp, and a border has nothing to follow.
    let hook = lamp(
        r##","points":[{"line":[[0.1,0.5],[0.9,0.5]]}],"stroke":6,"border":"#00ff00ff","level":1.0"##,
    );
    assert_eq!((px(&hook, 40, 29), px(&hook, 11, 11)), (LIT, [0, 0, 0]));
    assert_eq!(count(&hook, BORDER), 0);
    let (_, top, _, bottom) = extent(&hook, LIT);
    assert!(
        (5..=7).contains(&(bottom - top + 1)),
        "as thick as stroke says"
    );
}

#[test]
fn a_line_that_goes_nowhere_is_refused() {
    for points in [
        r#"[{"line":[[0,0]]}]"#,
        r#"[{"line":7}]"#,
        r#"[{"line":[[0,0],[1,1]],"width":"thick"}]"#,
        r#"[[[0,0],[1,0],[1,1]],{"width":3}]"#,
        r#"[[0,0],[1,0],{"line":[[0,0],[1,1]]}]"#,
    ] {
        let source = format!(
            r#"{{"width":80,"height":60,"root":{{"type":"led","rect":[0,0,9,9],"points":{points}}}}}"#
        );
        assert!(
            build_scene(&parse(&source).expect("parses")).is_err(),
            "{points}"
        );
    }
}
