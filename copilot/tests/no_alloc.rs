// SPDX-License-Identifier: GPL-3.0-only
//! A frame does not allocate, enforced rather than asserted in prose.
//!
//! A bare-metal cluster runs a fixed heap, so a renderer that allocates per
//! frame fragments it and fails hours later. Everywhere else that is a
//! comment; here it fails a build.
//!
//! It needs its own test binary to install a global allocator, and it is one
//! test function rather than three because the counter is a global and
//! `cargo test` runs a binary's functions in parallel.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose, compose_all};
use copilot::widget::ROOT;
use copilot::{MemorySurface, PixelFormat, Size};

/// Counts allocations, but only while armed: loading a scene is supposed to
/// allocate, and the question here is only ever about the frame.
struct Counting;

static ARMED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every method forwards to the system allocator unchanged, and the
// only additional work is an atomic increment on a counter, which allocates
// nothing and cannot unwind.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: `layout` is passed through untouched from a caller that has
        // already satisfied the trait's requirements.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as above; `ptr` came from `System.alloc` with this `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        if ARMED.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: as above.
        unsafe { System.realloc(ptr, layout, new) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Run `f` with the counter armed, and report how many allocations it made.
fn while_drawing(f: impl FnOnce()) -> usize {
    ALLOCS.store(0, Ordering::Relaxed);
    ARMED.store(true, Ordering::Relaxed);
    f();
    ARMED.store(false, Ordering::Relaxed);
    ALLOCS.load(Ordering::Relaxed)
}

/// Everything a frame needs, built before the counter is armed.
fn scene(text: &str) -> (copilot::widget::Tree, MemorySurface) {
    let doc = copilot::scene::parse(text).expect("scene must parse");
    let tree = copilot::scene::build(&doc).expect("scene must build");
    let bounds = tree.get(ROOT).unwrap().rect;
    let surface = MemorySurface::new(
        Size {
            w: bounds.size.w,
            h: bounds.size.h,
        },
        PixelFormat::Bgrx8888,
    );
    (tree, surface)
}

#[test]
fn a_frame_allocates_nothing() {
    a_round_gauge();
    a_scaled_image();
    a_damage_driven_frame();
    a_bound_label_that_has_not_changed();
    a_hazed_readout_that_changes();
    a_turned_group_that_changes();
    a_reflection_that_changes();
    a_counter_that_rolls();
    a_whole_scene(
        "curved bars",
        include_str!("../../examples/curved-bars.scene"),
    );
    a_whole_scene("lamps", include_str!("../../examples/lamps.scene"));
    a_whole_scene("held widgets", include_str!("../../examples/held.scene"));
    a_whole_scene("readouts", include_str!("../../examples/readout.scene"));
    a_whole_scene(
        "rulers on a path",
        include_str!("../../examples/path-ruler.scene"),
    );
    a_whole_scene(
        "banded tracks",
        include_str!("../../examples/band-tracks.scene"),
    );
    a_whole_scene("lit print", include_str!("../../examples/lit-print.scene"));
    print_that_lights_and_goes_out();
}

fn print_that_lights_and_goes_out() {
    // Its two colours are exchanged in place, and a haze on it is drawn
    // again into the picture it already holds.
    let (mut tree, mut surface) = scene(
        r##"{"width":200,"height":80,"root":
            {"type":"panel","rect":[0,0,200,80],"background":"#000000","children":[
            {"type":"label","rect":[10,10,180,20],"text":"CRUISE","color":"#35f08a",
             "off":"#0b2a18","haze":6,"name":"word"},
            {"type":"line","rect":[10,50,180,20],"width":4,"points":[[0,0.5],[1,0.5]],
             "color":"#ffffff","color_to":"#35f08a","off":"#12301a","name":"rule"}]}}"##,
    );
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let print = [tree.find("word"), tree.find("rule")].map(|id| id.expect("the print"));
    compose_all(&mut surface, &tree, res);
    tree.clear_damage();
    let n = while_drawing(|| {
        for on in [false, false, true] {
            for id in print {
                tree.set_lit(id, on).expect("it has two colours");
            }
            compose(&mut surface, &tree, tree.damage(), res);
            tree.clear_damage();
        }
    });
    assert_eq!(n, 0, "lighting print allocated {n} times");
}

/// Compose every widget of `text` and count: for the kinds whose drawing
/// builds a shape on the way, where a buffer on the heap would be the easy
/// thing to reach for.
fn a_whole_scene(what: &str, text: &str) {
    let (tree, mut surface) = scene(text);
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(&mut surface, &tree, res);
    let n = while_drawing(|| compose_all(&mut surface, &tree, res));
    assert_eq!(n, 0, "composing {what} allocated {n} times");
}

fn a_round_gauge() {
    // Arcs, a rim scale, a needle, a hub and a seven-segment readout: the
    // coverage sampler, the span emitters and the glyph path all at once.
    let (tree, mut surface) = scene(include_str!("scenes/gauge-left-normal.scene"));
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    // Once before arming: the first frame is where any lazily-built table
    // would appear, and it is not the frame under test.
    compose_all(&mut surface, &tree, res);

    let n = while_drawing(|| compose_all(&mut surface, &tree, res));
    assert_eq!(n, 0, "composing a dial allocated {n} times");
}

fn a_scaled_image() {
    // An image widget whose rectangle is not the image's own size has to scale
    // in place: a resampled copy would be an allocation sized by the widget's
    // area, every frame.
    let (tree, mut surface) = scene(include_str!("../../examples/image.scene"));
    let font = default_font();
    let mut images = ImageTable::new();
    let (hdr, pixels) = copilot::asset::qoi::decode(include_bytes!("../../examples/checker.qoi"))
        .expect("the checker must decode");
    images.push(
        copilot::asset::Image::new(hdr.width, hdr.height, pixels).expect("dimensions must agree"),
    );
    let anims = AnimTable::new();
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(&mut surface, &tree, res);

    let n = while_drawing(|| compose_all(&mut surface, &tree, res));
    assert_eq!(n, 0, "composing a scaled image allocated {n} times");
}

fn a_damage_driven_frame() {
    // The path a display actually runs: damage, compose, present.
    let (mut tree, mut surface) = scene(include_str!("scenes/gauge-left-normal.scene"));
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    compose_all(&mut surface, &tree, res);
    tree.clear_damage();

    let needle = tree.find("needle").expect("the dial has a needle");
    tree.set_reading(needle, 0.5)
        .expect("the needle takes a reading");

    let n = while_drawing(|| {
        compose(&mut surface, &tree, tree.damage(), res);
    });
    assert_eq!(n, 0, "a damage-driven frame allocated {n} times");
}

fn a_bound_label_that_has_not_changed() {
    // A display applies its bindings every frame, and most frames the number
    // on a readout is the one already there.
    let doc = copilot::scene::parse(
        r#"{"width":64,"height":16,"root":
            {"type":"label","rect":[0,0,64,16],"text":"--",
             "bind":{"gauge":"RPM","pad":5}}}"#,
    )
    .expect("scene must parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("scene must build");
    let mut surface = MemorySurface::new(Size { w: 64, h: 16 }, PixelFormat::Bgrx8888);
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    copilot::cogware_can::RPM.set(3500);
    // The first application is the one that changes the text, and may grow it.
    assert_eq!(scene.apply_gauges(), 1);
    compose_all(&mut surface, &scene.tree, res);
    scene.tree.clear_damage();

    let n = while_drawing(|| {
        assert_eq!(scene.apply_gauges(), 1);
        compose(&mut surface, &scene.tree, scene.tree.damage(), res);
    });
    assert_eq!(n, 0, "re-applying an unchanged reading allocated {n} times");
    let revs = scene.bindings[0].node;
    assert_eq!(scene.tree.get(revs).unwrap().kind.text(), Some(" 3500"));
    assert!(
        scene.tree.damage().is_empty(),
        "unchanged text is not damage"
    );
}

fn a_hazed_readout_that_changes() {
    // A haze is blended from a picture that is drawn again when the widget
    // changes, into memory taken when the widget was given its haze.
    let (mut tree, mut surface) = scene(
        r##"{"width":200,"height":120,"root":
            {"type":"panel","rect":[0,0,200,120],"background":"#000000","children":[
            {"type":"sevenseg","rect":[30,30,140,60],"text":"88","color":"#d8ffe6",
             "haze":12,"haze_strength":0.9,"shadow":3,"shadow_blur":6,"name":"speed"},
            {"type":"label","rect":[30,4,140,16],"text":"MPH","color":"#00ff66","haze":3}]}}"##,
    );
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let speed = tree.find("speed").expect("the scene has a readout");
    compose_all(&mut surface, &tree, res);
    tree.clear_damage();
    let held = tree.glow_memory();
    assert!(held > 0, "a haze holds a picture");

    let n = while_drawing(|| {
        // Shorter than what it replaces, so the text itself is not grown.
        tree.set_text(speed, "7").expect("a readout takes text");
        compose(&mut surface, &tree, tree.damage(), res);
        tree.clear_damage();
        compose_all(&mut surface, &tree, res);
    });
    assert_eq!(n, 0, "a changing haze allocated {n} times");
    assert_eq!(tree.glow_memory(), held);
}

fn a_turned_group_that_changes() {
    // Drawn upright into a picture taken when it was told to turn.
    let (mut tree, mut surface) = scene(
        r##"{"width":200,"height":160,"antialias":true,"root":
            {"type":"panel","rect":[0,0,200,160],"background":"#000000","children":[
            {"type":"panel","rect":[30,30,140,90],"rotate":20,"rotate_contents":true,"children":[
              {"type":"segbar","rect":[0,0,140,40],"segments":12,"haze":3,"name":"bar"},
              {"type":"sevenseg","rect":[0,50,60,30],"text":"88","rotate":-9,"name":"n"}]}]}}"##,
    );
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let (bar, readout) = (tree.find("bar").unwrap(), tree.find("n").unwrap());
    compose_all(&mut surface, &tree, res);
    tree.clear_damage();
    let held = tree.turn_memory();
    assert!(held > 0, "a turn holds a picture");
    let n = while_drawing(|| {
        tree.set_reading(bar, 0.7).expect("a bank takes a reading");
        tree.set_text(readout, "17").expect("a readout takes text");
        compose(&mut surface, &tree, tree.damage(), res);
        tree.clear_damage();
        compose_all(&mut surface, &tree, res);
    });
    assert_eq!(n, 0, "a turned group allocated {n} times");
    assert_eq!(tree.turn_memory(), held);
}

fn a_reflection_that_changes() {
    // Drawn into a picture taken when the reflection was added.
    let (mut tree, mut surface) = scene(
        r##"{"width":200,"height":160,"antialias":true,"root":
            {"type":"panel","rect":[0,0,200,160],"background":"#000000","children":[
            {"type":"segbar","rect":[10,10,140,40],"segments":12,"haze":3,"name":"bar"},
            {"type":"reflection","rect":[0,60,200,50],"blur":2},
            {"type":"reflection","rect":[0,0,200,70],"style":"double","offset_y":-9,"of":"bar"}]}}"##,
    );
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let bar = tree.find("bar").unwrap();
    compose_all(&mut surface, &tree, res);
    tree.clear_damage();
    let n = while_drawing(|| {
        tree.set_reading(bar, 0.7).expect("a bank takes a reading");
        compose(&mut surface, &tree, tree.damage(), res);
        tree.clear_damage();
        compose_all(&mut surface, &tree, res);
    });
    assert_eq!(n, 0, "a reflection allocated {n} times");
}

fn a_counter_that_rolls() {
    // The wheels turn on most frames of a drive, each a new text for the
    // counter and a wheel to repaint.
    let doc = copilot::scene::parse(
        r##"{"width":160,"height":40,"root":
            {"type":"odometer","rect":[0,0,160,40],"digits":6,"decimals":1,
             "bind":{"gauge":"TRIP_B","unit":"mi"}}}"##,
    )
    .expect("scene must parse");
    let mut scene = copilot::scene::build_scene(&doc).expect("scene must build");
    let mut surface = MemorySurface::new(Size { w: 160, h: 40 }, PixelFormat::Bgrx8888);
    let font = default_font();
    let (images, anims) = (ImageTable::new(), AnimTable::new());
    let res = Resources {
        images: &images,
        anims: &anims,
        font: &font,
        menus: &[],
        fonts: &[],
    };
    let mut kept = copilot::cogware_can::odo::Odometer::default();
    kept.set_odometer(1);
    kept.reset_trip(copilot::cogware_can::odo::Trip::B);
    // The first application is the one that grows the text to its width.
    kept.publish();
    assert_eq!(scene.apply_gauges(), 1);
    compose_all(&mut surface, &scene.tree, res);
    scene.tree.clear_damage();

    let mut repaints = 0;
    let n = while_drawing(|| {
        for _ in 0..600 {
            kept.advance(Some(1000), 16_667);
            kept.publish();
            scene.apply_gauges();
            repaints += usize::from(!scene.tree.damage().is_empty());
            compose(&mut surface, &scene.tree, scene.tree.damage(), res);
            scene.tree.clear_damage();
        }
    });
    assert_eq!(n, 0, "a rolling counter allocated {n} times");
    assert!(repaints > 30, "and it did roll: {repaints} repaints");
}
