// SPDX-License-Identifier: GPL-3.0-only
//! End-to-end: the example scenes, through every stage, to pixels. It runs
//! headless, so it catches a regression the simulator would only reveal to
//! someone looking at a window.

use copilot::asset::{AnimTable, ImageTable};
use copilot::font::default_font;
use copilot::render::{Resources, compose_all};
use copilot::widget::ROOT;
use copilot::{Color, MemorySurface, PixelFormat, Primitive, Rect, Size, Surface};

mod assets;
mod backend;
mod cluster;
mod menus;
mod pins;
mod segments;
mod touch;
mod z31;

/// Pixel at (x, y) as (b, g, r, x).
fn px(s: &MemorySurface, x: usize, y: usize) -> [u8; 4] {
    let o = y * s.stride() + x * 4;
    s.pixels()[o..o + 4].try_into().unwrap()
}

/// The render resources a test needs, with the built-in font.
fn res<'a>(images: &'a ImageTable, anims: &'a AnimTable) -> Resources<'a> {
    Resources {
        images,
        anims,
        font: FONT.get_or_init(default_font),
        menus: &[],
        fonts: &[],
    }
}

static FONT: std::sync::OnceLock<copilot::font::Font<'static>> = std::sync::OnceLock::new();

fn bgr(c: Color) -> [u8; 4] {
    [c.b, c.g, c.r, 255]
}

/// The example rig, whose menus and loom several of these tests borrow.
const MENU_RIG: &str = include_str!("../../../examples/z31.rig");

/// How many pixels of `s` are exactly the RGB colour `want`.
fn count_of(s: &MemorySurface, want: [u8; 3]) -> usize {
    s.pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| [p[2], p[1], p[0]] == want)
        .count()
}

/// Serialises the tests that drive the shared tell-tale banks.
static BANKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn banks() -> std::sync::MutexGuard<'static, ()> {
    // A test that panicked holding it left state, not information; the guard
    // clears on the way in so the next test is entitled to a clean pair.
    let g = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    cogware_can::indicators::apply(cogware_can::indicators::IndicatorSet::new());
    g
}

const TOUCH_SCENE: &str = include_str!("../../../examples/touch.scene");

/// Build the touch example, as the simulator does.
fn touch_scene() -> copilot::asset::Scene {
    let doc = copilot::scene::parse(TOUCH_SCENE).expect("the touch scene must parse");
    copilot::scene::build_scene(&doc).expect("the touch scene must build")
}
