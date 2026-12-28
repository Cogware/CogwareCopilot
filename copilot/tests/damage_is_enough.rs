// SPDX-License-Identifier: GPL-3.0-only
//! Damage has to be enough to repaint what actually changed.
//!
//! The pipeline every display here runs is: mark what moved, then repaint only
//! that. It is only correct if the second step reproduces what a full repaint
//! would have drawn -- so this renders a widget incrementally and whole, and
//! compares every pixel.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::{Kind, Lights, Node, ROOT, Tree};
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size};

const W: u32 = 120;
const H: u32 = 120;

fn surface() -> MemorySurface {
    MemorySurface::new(Size { w: W, h: H }, PixelFormat::Bgrx8888)
}

fn res<'a>(i: &'a ImageTable, a: &'a AnimTable, f: &'a copilot::font::Font<'a>) -> Resources<'a> {
    Resources {
        images: i,
        anims: a,
        font: f,
        menus: &[],
        fonts: &[],
    }
}

/// Walk a reading across a dial of `segments` cells, zero being a smooth one.
fn walk(segments: u32) {
    walk_kind(
        &format!("{segments}-segment dial"),
        Kind::Arc {
            start: 225,
            end: 495,
            value: 0.0,
            thickness: 10,
            fill: Color::rgb(0, 200, 57),
            track: Color::rgb(0, 62, 11),
            zones: Vec::new(),
            segments,
            gap: 2,
            cursor: Some(Color::rgb(207, 251, 0)),
            cursor_size: 0,
            lights: Lights::Bar,
        },
    );
}

#[test]
fn a_segmented_dial_repaints_every_segment_whose_state_changed() {
    walk(30);
}

/// Walk a reading across a widget of `kind` on a dark panel, repainting only
/// what damage names, and check the glass matches a full repaint at every step.
fn walk_kind(what: &str, kind: Kind) {
    let (mut images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    // One picture, for the kinds that draw one: four colours in a column,
    // so a pointer made of it shows which way up it is.
    let stripes = (0..32)
        .map(|i| match i / 8 {
            0 => Color::rgb(255, 0, 0),
            1 => Color::rgb(0, 255, 0),
            2 => Color::rgb(0, 0, 255),
            _ => Color::rgb(255, 255, 0),
        })
        .collect();
    images.push(copilot::asset::Image::new(2, 16, stripes).expect("a picture"));
    let r = res(&images, &anims, &font);

    let mut tree = Tree::new(Rect::new(0, 0, W, H));
    let panel = tree
        .push(
            ROOT,
            Node {
                rect: Rect::new(0, 0, W, H),
                kind: Kind::Panel {
                    background: Color::rgb(5, 7, 10),
                },
                visible: true,
                antialias: None,
                lean: 0,
                name: None,
                children: Vec::new(),
                parent: None,
            },
        )
        .expect("panel");
    let id = tree
        .push(
            panel,
            Node {
                rect: Rect::new(10, 10, 100, 100),
                kind,
                visible: true,
                antialias: Some(true),
                lean: 0,
                name: None,
                children: Vec::new(),
                parent: None,
            },
        )
        .expect("widget");

    let mut incremental = surface();
    tree.set_reading(id, 0.0)
        .expect("the widget takes a reading");
    compose_all(&mut incremental, &tree, r);
    tree.clear_damage();

    // Small steps, because the bug being hunted is a cell whose state changed
    // without the damage covering it -- which happens at a boundary, and a big
    // jump would step over the boundaries rather than onto them.
    let steps = 200;
    for i in 1..=steps {
        let value = i as f32 / steps as f32;
        tree.set_reading(id, value)
            .expect("the widget takes a reading");
        compose(&mut incremental, &tree, tree.damage(), r);
        tree.clear_damage();

        let mut whole = surface();
        compose_all(&mut whole, &tree, r);
        for y in 0..H as usize {
            for x in 0..W as usize {
                let o = y * incremental.stride() + x * 4;
                assert_eq!(
                    incremental.pixels()[o..o + 4],
                    whole.pixels()[o..o + 4],
                    "{what} at {value}: pixel {x},{y} was left showing the old reading"
                );
            }
        }
    }
}

#[test]
fn a_needle_repaints_everywhere_it_has_swept() {
    walk_kind(
        "needle",
        Kind::Needle {
            start: 225,
            end: 495,
            value: 0.0,
            width: 6,
            hub: 8,
            color: Color::rgb(220, 60, 60),
            shape: copilot::widget::NeedleShape::Bar,
            tip: 0,
            tail: 0,
            inset: 0,
            length: 0,
            points: Vec::new(),
            image: 0,
            pivot: None,
            hub_color: Color::rgb(220, 60, 60),
            cap: 0,
            cap_color: Color::BLACK,
        },
    );
}

#[test]
fn a_bank_of_cells_repaints_every_cell_that_changed() {
    walk_kind(
        "segbar",
        Kind::SegBar {
            value: 0.0,
            segments: 16,
            gap: 2,
            fill: Color::rgb(0, 200, 57),
            fill_to: Color::rgb(0, 200, 57),
            track: Color::rgb(0, 62, 11),
            track_shape: copilot::widget::TrackShape::Lit,
            zones: Vec::new(),
            cursor: Some(Color::rgb(207, 251, 0)),
            cursor_size: 0,
            lights: Lights::Bar,
            vertical: false,
            profile: Vec::new(),
            height: 1.0,
            divisions: 0,
            div_gap: 0,
            accent: None,
            edges: Default::default(),
            columns: Default::default(),
        },
    );
}

#[test]
fn a_smooth_dial_repaints_everything_that_moved() {
    walk(0);
}

/// Move a bank's reading and its second axis in interleaved small steps,
/// repainting only what damage names, and compare with a full repaint at
/// every step. `aa` is whether the bank is antialiased.
fn walk_bank(what: &str, kind: Kind, aa: bool) {
    for (lean, haze) in [(0, 0), (20, 0), (-35, 0), (20, 5)] {
        walk_leaning_bank(what, kind.clone(), aa, lean, haze);
    }
}

fn walk_leaning_bank(what: &str, kind: Kind, aa: bool, lean: i8, haze: u32) {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let r = res(&images, &anims, &font);
    let node = |rect, kind, antialias, lean| Node {
        rect,
        kind,
        visible: true,
        antialias,
        lean,
        name: None,
        children: Vec::new(),
        parent: None,
    };
    let mut tree = Tree::new(Rect::new(0, 0, W, H));
    let background = Color::rgb(5, 7, 10);
    let panel = tree
        .push(
            ROOT,
            node(Rect::new(0, 0, W, H), Kind::Panel { background }, None, 0),
        )
        .expect("panel");
    // Off the pixel grid in both directions, so cell edges are fractional.
    let id = tree
        .push(panel, node(Rect::new(7, 9, 101, 97), kind, Some(aa), lean))
        .expect("bank");
    // A haze paints past the box, and a shadow with a soft edge past that.
    if haze > 0 {
        let depth = copilot::widget::shadow::Depth {
            glow: haze,
            glow_strength: 160,
            soft: haze,
            ..copilot::widget::shadow::Depth::NONE
        };
        tree.set_depth(id, depth).expect("depth");
        let cast = copilot::widget::shadow::Shadow {
            distance: 4,
            color: Color::rgba(0, 0, 0, 128),
        };
        tree.set_shadow(id, Some(cast)).expect("shadow");
    }

    let mut incremental = surface();
    compose_all(&mut incremental, &tree, r);
    tree.clear_damage();

    let mut check = |tree: &mut Tree, step: &str| {
        compose(&mut incremental, tree, tree.damage(), r);
        tree.clear_damage();
        let mut whole = surface();
        compose_all(&mut whole, tree, r);
        assert!(
            incremental.pixels() == whole.pixels(),
            "{what} leaning {lean} haze {haze}, {step}: a partial repaint left something a full one would not"
        );
    };
    // Up and back down, each axis on its own period so every pairing of a
    // cell boundary with a dash boundary comes up.
    // A haze is blurred again at every change, so it gets a shorter walk:
    // enough to cross a cell boundary both ways.
    let steps = if haze > 0 { 12 } else { 80 };
    for i in 0..=steps {
        let reading = triangle(i * if haze > 0 { 5 } else { 1 }, 37);
        let height = triangle(i, 23);
        tree.set_reading(id, reading)
            .expect("a bank takes a reading");
        check(&mut tree, &format!("reading {reading}"));
        tree.set_height(id, height).expect("a bank has a height");
        check(&mut tree, &format!("height {height} at reading {reading}"));
    }
}

/// A wave from 0 to 1 and back with `period` steps a side.
fn triangle(i: u32, period: u32) -> f32 {
    let phase = i % (2 * period);
    let up = if phase <= period {
        phase
    } else {
        2 * period - phase
    };
    up as f32 / period as f32
}

#[test]
fn a_bank_repaints_what_its_reading_and_its_height_changed_in_every_arrangement() {
    use copilot::widget::TrackShape;
    let curve: Vec<f32> = (0..12).map(|i| 0.3 + 0.7 * (i as f32 / 11.0)).collect();
    for lights in [Lights::Bar, Lights::All, Lights::One] {
        for vertical in [false, true] {
            for track_shape in [TrackShape::Lit, TrackShape::Envelope, TrackShape::Box] {
                for (divisions, div_gap) in [(0, 0), (7, 1), (7, 0)] {
                    for profile in [Vec::new(), curve.clone()] {
                        for (cursor, cursor_size) in [(None, 0), (Some(Color::rgb(207, 251, 0)), 3)]
                        {
                            for aa in [false, true] {
                                let what = format!(
                                    "{lights:?} vertical={vertical} {track_shape:?} {divisions}/{div_gap} \
                                     profiled={} cursor={cursor_size} aa={aa}",
                                    !profile.is_empty()
                                );
                                walk_bank(
                                    &what,
                                    Kind::SegBar {
                                        value: 0.0,
                                        segments: 12,
                                        gap: 2,
                                        fill: Color::rgb(0, 200, 57),
                                        fill_to: Color::rgb(200, 40, 0),
                                        track: Color::rgb(0, 62, 11),
                                        track_shape,
                                        zones: Vec::new(),
                                        cursor,
                                        cursor_size,
                                        lights,
                                        vertical,
                                        profile: profile.clone(),
                                        height: 1.0,
                                        divisions,
                                        div_gap,
                                        accent: None,
                                        edges: Default::default(),
                                        columns: Default::default(),
                                    },
                                    aa,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_smooth_bar_repaints_the_strip_its_edge_crossed_in_every_arrangement() {
    use copilot::widget::Zone;
    let zones = vec![
        Zone {
            at: 0.5,
            color: Color::rgb(210, 153, 34),
            cursor: None,
            track: None,
        },
        Zone {
            at: 0.8,
            color: Color::rgb(248, 81, 73),
            cursor: None,
            track: None,
        },
    ];
    for vertical in [false, true] {
        for banded in [false, true] {
            walk_kind(
                &format!("bar vertical={vertical} banded={banded}"),
                Kind::Bar {
                    value: 0.0,
                    fill: Color::rgb(0, 200, 57),
                    track: Color::rgb(0, 62, 11),
                    zones: if banded { zones.clone() } else { Vec::new() },
                    vertical,
                },
            );
        }
    }
}

#[test]
fn a_readout_repaints_the_digits_that_changed() {
    let (images, anims, font) = (ImageTable::new(), AnimTable::new(), default_font());
    let r = res(&images, &anims, &font);
    for (digits, thickness, antialias) in [(0, 3, false), (4, 3, false), (4, 3, true), (3, 6, true)]
    {
        let mut tree = Tree::new(Rect::new(0, 0, W, H));
        // Something behind it: a readout paints its segments and nothing
        // else, so it is the panel that takes a digit away.
        let panel = tree
            .push(
                ROOT,
                Node {
                    rect: Rect::new(0, 0, W, H),
                    kind: Kind::Panel {
                        background: Color::rgb(5, 7, 10),
                    },
                    visible: true,
                    antialias: None,
                    lean: 0,
                    name: None,
                    children: Vec::new(),
                    parent: None,
                },
            )
            .expect("panel");
        let id = tree
            .push(
                panel,
                Node {
                    rect: Rect::new(3, 20, 113, 50),
                    kind: Kind::SevenSeg {
                        text: String::new(),
                        color: Color::rgb(0, 200, 57),
                        ghost: Color::rgb(0, 40, 11),
                        thickness,
                        digits,
                        style: copilot::widget::readout::SegStyle::default(),
                    },
                    visible: true,
                    antialias: Some(antialias),
                    lean: 0,
                    name: None,
                    children: Vec::new(),
                    parent: None,
                },
            )
            .expect("readout");
        let mut incremental = surface();
        compose_all(&mut incremental, &tree, r);
        tree.clear_damage();
        // Counting, a carry, a width change, a point arriving and leaving,
        // a sign, and more digits than the field has.
        let shown = [
            "0", "1", "9", "10", "11", "99", "100", "9.5", "9.6", "10.6", "106", "-12", "12",
            "8888", "8889", "12345", "12346", "", "7",
        ];
        for text in shown {
            tree.set_text(id, text).expect("a readout takes text");
            compose(&mut incremental, &tree, tree.damage(), r);
            tree.clear_damage();
            let mut whole = surface();
            compose_all(&mut whole, &tree, r);
            assert!(
                incremental.pixels() == whole.pixels(),
                "digits={digits}, {text:?}: a partial repaint left an old digit showing"
            );
        }
        // One bar going out is that bar, not the cell it is in.
        tree.set_text(id, "8").expect("a readout takes text");
        tree.clear_damage();
        tree.set_text(id, "0").expect("a readout takes text");
        let marked: usize = tree.damage().rects().iter().map(|r| r.area()).sum();
        let cell = 113 / digits.max(1) as usize * 50;
        assert!(
            marked > 0 && marked < cell / 4,
            "{marked} px of a {cell} px cell"
        );
    }
}

#[test]
fn a_needle_of_every_shape_repaints_everywhere_it_has_swept() {
    use copilot::widget::NeedleShape;
    let arrow = vec![
        (1.0, 0.0),
        (0.2, 0.12),
        (-0.3, 0.05),
        (-0.3, -0.05),
        (0.2, -0.12),
    ];
    for shape in [
        NeedleShape::Bar,
        NeedleShape::Taper,
        NeedleShape::Points,
        NeedleShape::Image,
    ] {
        for (tail, inset, length) in [(0, 0, 0), (14, 0, 0), (0, 20, 0), (10, 0, 30)] {
            // A pivot off the picture's centre, for the shape that reads one.
            let pivot = (shape == NeedleShape::Image && tail > 0).then_some((0.2, 0.7));
            walk_kind(
                &format!("{shape:?} needle tail={tail} inset={inset} length={length}"),
                Kind::Needle {
                    start: 225,
                    end: 495,
                    value: 0.0,
                    width: 9,
                    hub: 7,
                    color: Color::rgb(220, 60, 60),
                    shape,
                    tip: 2,
                    tail,
                    inset,
                    length,
                    points: arrow.clone(),
                    image: 0,
                    pivot,
                    hub_color: Color::rgb(40, 40, 40),
                    cap: 3,
                    cap_color: Color::rgb(200, 200, 200),
                },
            );
        }
    }
}
