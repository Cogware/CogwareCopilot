// SPDX-License-Identifier: GPL-3.0-only
//! The two ways of running with no window: one frame to a file, and a sweep
//! of every reading that times the damage-driven path a display runs.

use std::path::Path;
use std::time::{Duration, Instant};

use copilot::font::{Font, default_font};
use copilot::render::{Pages, compose, compose_all};
use copilot::scene::Binding;
use copilot::widget::Tree;
use copilot::{Color, MemorySurface, PixelFormat, Rect, Size, Surface};

use crate::load::{Loaded, load, load_rig, screen};
use crate::res;

/// Frames in one sweep from empty to full and back.
const SWEEP_FRAMES: u32 = 240;

/// Somewhere to draw with no window, whose pixels can be looked at after.
pub(crate) trait Glass: Surface {
    /// How many frames back the buffer being drawn into was last drawn:
    /// each frame repaints what that many frames damaged.
    const PAGES: usize;
    /// A black one of `size`.
    fn new(size: Size) -> Self;
    /// What has been drawn, four bytes a pixel.
    fn drawn(&self) -> &[u8];
}

impl Glass for MemorySurface {
    const PAGES: usize = 1;
    fn new(size: Size) -> Self {
        MemorySurface::new(size, PixelFormat::Bgrx8888)
    }
    fn drawn(&self) -> &[u8] {
        self.pixels()
    }
}

/// A surface that is written and never read back, drawn into two pages
/// turned alternately: what a framebuffer in memory too slow to read is to
/// the renderer, and so what a scene costs on one.
pub(crate) struct WriteOnly(MemorySurface);

impl Surface for WriteOnly {
    fn size(&self) -> Size {
        self.0.size()
    }
    fn format(&self) -> PixelFormat {
        self.0.format()
    }
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        self.0.fill_span(x, y, count, color);
    }
    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.0.blit_span(x, y, src);
    }
    fn present(&mut self, damage: Option<Rect>) {
        self.0.present(damage);
    }
}

impl Glass for WriteOnly {
    const PAGES: usize = 2;
    fn new(size: Size) -> Self {
        Self(<MemorySurface as Glass>::new(size))
    }
    fn drawn(&self) -> &[u8] {
        self.0.pixels()
    }
}

/// Render one frame to a PPM and return.
///
/// No window, no clock and no reload watch, so it works over a terminal and
/// finishes with an exit status a script can test.
pub(crate) fn shoot<G: Glass>(
    path: &Path,
    out: &Path,
    rig_path: Option<&Path>,
    at: Option<f32>,
) -> Result<(), String> {
    let mut scene = load(path)?;
    if let Some(fraction) = at {
        drive(&mut scene.tree, &scene.bindings, fraction);
    }
    let Size { w, h } = screen(&scene.tree)?;
    let menus = match rig_path {
        Some(rp) => load_rig(rp)?.menus,
        None => Vec::new(),
    };

    let mut surface = G::new(Size { w, h });
    let font: Font<'static> = default_font();
    compose_all(
        &mut surface,
        &scene.tree,
        res(&scene.images, &scene.clips, &scene.fonts, &font, &menus),
    );

    let mut bytes = format!("P6\n{w} {h}\n255\n").into_bytes();
    bytes.reserve((w as usize) * (h as usize) * 3);
    for px in surface.drawn().as_chunks::<4>().0 {
        // The surface is BGRX; PPM wants RGB.
        bytes.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    std::fs::write(out, bytes).map_err(|e| format!("cannot write {}: {e}", out.display()))
}

/// What a run of frames cost.
#[derive(Default)]
struct Cost {
    frames: u32,
    /// Frames that damaged anything.
    drawn: u32,
    spent: Duration,
    worst: Duration,
    pixels: u64,
    rects: u64,
}

impl Cost {
    fn line(&self, what: &str) -> String {
        let us = self.spent.as_secs_f64() * 1e6;
        let per_frame = us / f64::from(self.frames.max(1));
        let per_pixel = if self.pixels == 0 {
            0.0
        } else {
            us / self.pixels as f64
        };
        format!(
            "{what:<34} {per_frame:>9.1} us/frame  worst {:>8.1} us  {:>7} px/frame  {:>4.1} rects  {per_pixel:>7.4} us/px  {} of {} frames drawn",
            self.worst.as_secs_f64() * 1e6,
            self.pixels / u64::from(self.frames.max(1)),
            self.rects as f64 / f64::from(self.frames.max(1)),
            self.drawn,
            self.frames,
        )
    }
}

/// How far along its scale a reading is on frame `frame` of a sweep: up to
/// full by half way and back down.
fn swept(frame: u32) -> f32 {
    let at = frame % SWEEP_FRAMES;
    let half = SWEEP_FRAMES / 2;
    at.min(SWEEP_FRAMES - at) as f32 / half as f32
}

/// Put every binding in `driven` at `fraction` of its scale.
fn drive(tree: &mut Tree, driven: &[Binding], fraction: f32) {
    for binding in driven {
        // A tell-tale is a bit on the bus: it is lit or it is not.
        let fraction = match binding.indicator {
            Some(_) => fraction.round(),
            None => fraction,
        };
        binding.apply_value(tree, binding.value_at(fraction));
    }
}

/// Sweep `driven` for `frames` frames, composing only what each damages.
fn run_sweep<G: Glass>(
    surface: &mut G,
    scene: &mut Loaded,
    driven: &[Binding],
    frames: u32,
) -> Cost {
    let font: Font<'static> = default_font();
    let mut cost = Cost::default();
    let mut pages = Pages::new(G::PAGES);
    for frame in 1..=frames {
        drive(&mut scene.tree, driven, swept(frame));
        let began = Instant::now();
        // The other page missed the frame before this one.
        let repaint = pages.turn(scene.tree.damage());
        compose(
            surface,
            &scene.tree,
            &repaint,
            res(&scene.images, &scene.clips, &scene.fonts, &font, &[]),
        );
        let took = began.elapsed();
        let rects = scene.tree.damage().rects();
        cost.frames += 1;
        cost.drawn += u32::from(!rects.is_empty());
        cost.spent += took;
        cost.worst = cost.worst.max(took);
        cost.rects += rects.len() as u64;
        cost.pixels += rects
            .iter()
            .map(|r| u64::from(r.size.w) * u64::from(r.size.h))
            .sum::<u64>();
        scene.tree.clear_damage();
    }
    cost
}

/// What a binding drives, as a line of a report names it.
fn described(tree: &Tree, binding: &Binding) -> String {
    let Some(node) = tree.get(binding.node) else {
        return String::from("(gone)");
    };
    let kind = format!("{:?}", node.kind);
    let kind = kind.split([' ', '{', '(']).next().unwrap_or("");
    let name = node.name.as_deref().unwrap_or("");
    format!("{kind} {name:?} {}x{}", node.rect.size.w, node.rect.size.h)
}

/// Sweep every bound widget of the scene at `path`, together and then one
/// at a time, and print what composing each frame's damage cost.
pub(crate) fn sweep<G: Glass>(path: &Path) -> Result<(), String> {
    let began = Instant::now();
    let mut scene = load(path)?;
    let built = began.elapsed();
    let Size { w, h } = screen(&scene.tree)?;
    let mut surface = G::new(Size { w, h });
    let font: Font<'static> = default_font();
    println!(
        "{}: {w}x{h}, {} widgets, {} bound, {} KiB of glow, built in {:.1} ms",
        path.display(),
        scene.tree.len(),
        scene.bindings.len(),
        scene.tree.glow_memory() / 1024,
        built.as_secs_f64() * 1e3,
    );

    for pass in ["first", "second"] {
        let began = Instant::now();
        compose_all(
            &mut surface,
            &scene.tree,
            res(&scene.images, &scene.clips, &scene.fonts, &font, &[]),
        );
        println!(
            "{pass} whole frame: {:.1} ms",
            began.elapsed().as_secs_f64() * 1e3
        );
    }
    scene.tree.clear_damage();

    let all = scene.bindings.clone();
    let cost = run_sweep(&mut surface, &mut scene, &all, SWEEP_FRAMES);
    println!("{}", cost.line("first sweep, everything"));
    let cost = run_sweep(&mut surface, &mut scene, &all, SWEEP_FRAMES);
    println!("{}", cost.line("second sweep, everything"));
    let cost = run_sweep(&mut surface, &mut scene, &[], SWEEP_FRAMES);
    println!("{}", cost.line("nothing moving"));

    for binding in &all {
        let what = described(&scene.tree, binding);
        let one = core::slice::from_ref(binding);
        let cost = run_sweep(&mut surface, &mut scene, one, SWEEP_FRAMES);
        println!("{}", cost.line(&what));
    }

    // Stopped part way, so the readings are not where the scene had them,
    // and checked against the scene loaded again: this one's hazes are kept
    // from frame to frame, and it is the keeping that is in question.
    let stopped = SWEEP_FRAMES / 3;
    run_sweep(&mut surface, &mut scene, &all, stopped);
    let mut afresh = load(path)?;
    drive(&mut afresh.tree, &afresh.bindings, swept(stopped));
    let mut whole = G::new(Size { w, h });
    compose_all(
        &mut whole,
        &afresh.tree,
        res(&afresh.images, &afresh.clips, &afresh.fonts, &font, &[]),
    );
    let differs = |(a, b): &(&[u8], &[u8])| a != b;
    let pixels = surface.drawn().chunks(4).zip(whole.drawn().chunks(4));
    let wrong = pixels.clone().filter(differs).count();
    match pixels.clone().position(|pair| differs(&pair)) {
        None => Ok(()),
        Some(first) => Err(format!(
            "{wrong} pixel(s) differ from the same scene painted whole, the first at {},{}",
            first as u32 % w,
            first as u32 / w
        )),
    }
}
