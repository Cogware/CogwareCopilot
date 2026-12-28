// SPDX-License-Identifier: GPL-3.0-only
#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

//! A window that renders a copilot scene file, and reloads it when it changes.
//!
//! It repaints the whole tree every frame, so what you see is the scene as
//! written rather than as the damage tracker believes it to be. `--damage`
//! switches to the damage-driven path a display actually runs, and comparing
//! the two is how a missing repaint gets caught.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

mod headless;
mod load;
mod pad;
#[cfg(test)]
mod tests;

use copilot::Point;
use copilot::asset::{AnimTable, ImageTable};
use copilot::font::{Font, default_font};
use copilot::input::{Gesture, Phase, Recognizer, Touch};
use copilot::menu::Menu;
use copilot::render::{Resources, Transition, compose_all, frame, transition};
use copilot::scene::Event;
use copilot::widget::{Kind, NodeId, Tree};
use copilot::{Color, MemorySurface, PixelFormat, Size, Surface};
use load::{Loaded, load, load_rig, scene_for_mode, screen};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};

/// How often the scene file is checked for changes.
const POLL: Duration = Duration::from_millis(250);

/// Frames a second the window is paced to.
const TARGET_FPS: usize = 60;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut path: Option<PathBuf> = None;
    let mut damage_only = false;
    let mut ppm: Option<PathBuf> = None;
    let mut rig: Option<PathBuf> = None;
    let mut sweep = false;
    let mut write_only = false;
    let mut at: Option<f32> = None;

    while let Some(a) = args.next() {
        match a.as_str() {
            "--ppm" => ppm = Some(value_of("--ppm", args.next())),
            "--rig" => rig = Some(value_of("--rig", args.next())),
            "--damage" => damage_only = true,
            "--sweep" => sweep = true,
            "--write-only" => write_only = true,
            "--at" => at = args.next().and_then(|v| v.parse().ok()).or(Some(0.0)),
            "-h" | "--help" => return usage(),
            flag if flag.starts_with('-') => {
                eprintln!("copilot-sim: unknown option {flag}");
                usage();
                std::process::exit(2);
            }
            other => path = Some(PathBuf::from(other)),
        }
    }

    let Some(path) = path else {
        usage();
        std::process::exit(2);
    };

    let outcome = match ppm {
        Some(out) if write_only => {
            headless::shoot::<headless::WriteOnly>(&path, &out, rig.as_deref(), at)
        }
        Some(out) => headless::shoot::<MemorySurface>(&path, &out, rig.as_deref(), at),
        None if sweep && write_only => headless::sweep::<headless::WriteOnly>(&path),
        None if sweep => headless::sweep::<MemorySurface>(&path),
        None => run(&path, damage_only, rig.as_deref()),
    };
    if let Err(e) = outcome {
        eprintln!("copilot-sim: {e}");
        std::process::exit(1);
    }
}

/// The path following `flag`, or exit with a usage error when there is none.
fn value_of(flag: &str, value: Option<String>) -> PathBuf {
    match value {
        Some(v) => PathBuf::from(v),
        None => {
            eprintln!("copilot-sim: {flag} needs a path");
            std::process::exit(2);
        }
    }
}

fn usage() {
    eprintln!("usage: copilot-sim [--damage] [--rig <file>] [--ppm <out> [--at <0..1>]]");
    eprintln!("                   [--sweep] [--write-only] <scene file>");
    eprintln!();
    eprintln!("  --damage      render only what the damage tracker reports dirty,");
    eprintln!("                so a missing repaint shows up as a missing widget");
    eprintln!("  --rig <file>  load that rig's menus and open a button pad window,");
    eprintln!("                so a menu widget in the scene can be driven, and");
    eprintln!("                cycle the display's modes with TAB");
    eprintln!("  --ppm <out>   render one frame to a binary PPM and exit, for");
    eprintln!("                checking a scene where there is no display");
    eprintln!("  --at <0..1>   with --ppm, put every bound widget that far along its");
    eprintln!("                scale first");
    eprintln!("  --sweep       sweep every bound widget with no window and print");
    eprintln!("                what composing each frame's damage cost");
    eprintln!("  --write-only  with --ppm or --sweep, draw as on a framebuffer that");
    eprintln!("                cannot be read back and turns two pages");
    eprintln!();
    eprintln!("  The mouse is the finger: click a widget to tap it, drag across");
    eprintln!("  the window to swipe a pager. What each touch turned out to mean");
    eprintln!("  is printed, so a scene can be checked without a panel.");
}

fn run(path: &Path, damage_only: bool, rig_path: Option<&Path>) -> Result<(), String> {
    let mut scene = load(path)?;
    let Size { w, h } = screen(&scene.tree)?;

    // A desktop has the memory, so the simulator always lends a second buffer
    // and a cross-fade previews here even when the board it is for cannot.
    let mut surface =
        MemorySurface::new(Size { w, h }, PixelFormat::Bgrx8888).with_scratch_buffer();
    let mut window = Window::new(
        &format!("copilot — {}", path.display()),
        w as usize,
        h as usize,
        WindowOptions {
            resize: false,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("cannot open a window: {e}"))?;
    window.set_target_fps(TARGET_FPS);

    // The rig owns the menus and the modes. Without one a menu widget draws
    // its placeholder and there is nothing for TAB to switch between.
    let rig = rig_path.map(load_rig).transpose()?;
    let rig_dir = rig_path
        .and_then(Path::parent)
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let mut menus = rig.as_ref().map(|r| r.menus.clone()).unwrap_or_default();
    let mut pad = match rig {
        Some(_) => Some(pad::Pad::new()?),
        None => None,
    };
    let mut driven = menu_widget(&scene.tree);
    let mut mode = 0usize;
    let mut swap: Option<Swap> = None;

    // The mouse stands in for a finger: one pointer with one button is exactly
    // the shape of the single-touch panel the core crate recognises.
    let mut finger = Recognizer::new();
    let mut was_down = false;

    // The monotonic source the core crate refuses to invent for itself.
    let started = Instant::now();
    let mut last_us = 0u64;
    let mut stamp = mtime(path);
    let mut polled = Instant::now();

    let font: Font<'static> = default_font();
    // The first frame has nothing to be incremental against.
    compose_all(
        &mut surface,
        &scene.tree,
        res(&scene.images, &scene.clips, &scene.fonts, &font, &menus),
    );
    let mut buffer = vec![0u32; (w * h) as usize];

    while window.is_open() && !window.is_key_down(Key::Escape) {
        if polled.elapsed() >= POLL {
            polled = Instant::now();
            let now = mtime(path);
            if now.is_some() && now != stamp {
                stamp = now;
                match load(path) {
                    Ok(reloaded) => {
                        scene = reloaded;
                        // The old tree's node ids meant something in the old
                        // tree. A finger still down when the file was saved
                        // would tap whatever inherited its id.
                        finger.forget();
                        // A reloaded scene shares nothing with the old one, so
                        // the previous frame's pixels are meaningless.
                        surface.clear(Color::BLACK);
                        compose_all(
                            &mut surface,
                            &scene.tree,
                            res(&scene.images, &scene.clips, &scene.fonts, &font, &menus),
                        );
                        // It marks itself wholly dirty when built and has just
                        // been painted in full.
                        scene.tree.clear_damage();
                        driven = menu_widget(&scene.tree);
                        eprintln!("reloaded {}", path.display());
                    }
                    // A half-saved file is normal while someone is editing;
                    // keep showing the last good scene rather than exiting.
                    Err(e) => eprintln!("{}: {e}", path.display()),
                }
            }
        }

        // Touches are skipped during a transition, when the tree being touched
        // is on its way out.
        let mut want_mode: Option<usize> = None;
        if swap.is_none() {
            let now_us = started.elapsed().as_micros() as u64;
            let event = pointer(&window, &mut finger, &mut was_down, now_us)
                .and_then(|g| copilot::scene::dispatch(&mut scene.tree, &scene.hotspots, g));
            if let Some(event) = &event {
                copilot::scene::slide(&mut scene.tree, &mut scene.anims, event);
            }
            // The menus live on the rig, so pressing one is the host's job --
            // which here is this file.
            let mut pressed = None;
            match event {
                Some(Event::Paged { page, .. }) => eprintln!("page {page}"),
                Some(Event::Menu { menu, button }) => {
                    eprintln!("menu {menu}: {button:?}");
                    if menus
                        .iter_mut()
                        .find(|m| m.name == menu)
                        .is_some_and(|m| m.press(button))
                    {
                        pressed = Some(menu);
                    }
                }
                // A finger on the menu itself: the row under it answers.
                Some(Event::MenuTap {
                    menu,
                    node,
                    at,
                    held,
                }) => {
                    if menus.iter_mut().find(|m| m.name == menu).is_some_and(|m| {
                        copilot::scene::tap_menu(&scene.tree, node, at, held, m, &font)
                    }) {
                        pressed = Some(menu);
                    }
                }
                // A display on a bus would ask the master and wait to be told;
                // there is no master here, so the mode is taken directly and
                // the transition can still be watched.
                Some(Event::Mode { mode: wanted }) => {
                    match rig.as_ref().and_then(|r| r.mode_named(&wanted)) {
                        Some(next) => want_mode = Some(next),
                        None => eprintln!("no mode called {wanted}"),
                    }
                }
                // No car either, so a scene's own switch is the headlights.
                Some(Event::Emit { name }) if name == "lights" => {
                    use copilot::cogware_can::indicators::{self, Indicator};
                    indicators::set(Indicator::LowBeam, !indicators::get(Indicator::LowBeam));
                }
                Some(Event::Emit { name }) => eprintln!("emit {name}"),
                None => {}
            }
            if let Some(name) = pressed {
                want_mode = want_mode.or(pressed_menu(&mut menus, &name, rig.as_ref()));
                scene.tree.mark_menu(&name);
            }
        }

        // TAB cycles; a scene's own `mode` button names one. Both land here.
        if window.is_key_pressed(Key::Tab, KeyRepeat::No)
            && let Some(next) = rig.as_ref().and_then(|r| next_mode(mode, r.modes.len()))
        {
            want_mode = Some(next);
        }

        if let Some(next) = want_mode.filter(|n| *n != mode)
            && swap.is_none()
            && let (Some(r), Some(n)) = (rig.as_ref(), scene.node)
        {
            match scene_for_mode(r, n, next, &rig_dir) {
                Ok(into) => {
                    eprintln!("mode {} -> {}", r.modes[mode], r.modes[next]);
                    mode = next;
                    swap = Some(Swap {
                        into,
                        started: Instant::now(),
                        transition: r.transition,
                        duration_ms: r.transition_ms.max(1),
                    });
                }
                Err(e) => eprintln!("{e}"),
            }
        }

        let in_transition = match swap.take() {
            Some(s) => {
                let t = s.started.elapsed().as_millis() as f32 / s.duration_ms as f32;
                if t >= 1.0 {
                    scene = s.into;
                    finger.forget();
                    driven = menu_widget(&scene.tree);
                    compose_all(
                        &mut surface,
                        &scene.tree,
                        res(&scene.images, &scene.clips, &scene.fonts, &font, &menus),
                    );
                    false
                } else {
                    transition(
                        &mut surface,
                        &scene.tree,
                        res(&scene.images, &scene.clips, &scene.fonts, &font, &menus),
                        &s.into.tree,
                        res(&s.into.images, &s.into.clips, &s.into.fonts, &font, &menus),
                        s.transition,
                        t,
                    );
                    swap = Some(s);
                    true
                }
            }
            None => false,
        };

        if let Some(p) = pad.as_mut() {
            if !p.is_open() {
                pad = None;
            } else if let Some(button) = p.press()
                && let Some((id, name)) = driven.as_ref()
                && let Some(m) = menus.iter_mut().find(|m| &m.name == name)
                && m.press(button)
            {
                // The menu lives outside the tree, so the widget showing it
                // has to be told that what it draws has moved.
                scene.tree.touch(*id);
            }
        }

        // Advance animations before drawing, so a frame shows the state the
        // clock says it should rather than the previous one.
        let now_us = started.elapsed().as_micros() as u64;
        let elapsed_us = now_us.saturating_sub(last_us);
        scene.anims.tick(&mut scene.tree, now_us);
        copilot::anim::tick_playback(&mut scene.tree, &scene.clips, elapsed_us);
        copilot::anim::tick_charts(&mut scene.tree, elapsed_us);
        last_us = now_us;

        // A transition has already painted the whole surface this frame.
        if !in_transition {
            let resources = res(&scene.images, &scene.clips, &scene.fonts, &font, &menus);
            if damage_only {
                frame(&mut surface, &mut scene.tree, resources);
            } else {
                compose_all(&mut surface, &scene.tree, resources);
                scene.tree.clear_damage();
                surface.present(None);
            }
        }

        if let Some(p) = pad.as_mut() {
            p.show(&font)?;
        }
        pack_into(&surface, &mut buffer);
        window
            .update_with_buffer(&buffer, w as usize, h as usize)
            .map_err(|e| format!("cannot present: {e}"))?;
    }
    Ok(())
}

/// Repack a BGRX surface into the 0RGB words minifb wants.
///
/// The surface stores what a real framebuffer would, so the simulator shows
/// what the hardware path actually produces.
pub(crate) fn pack_into(surface: &MemorySurface, out: &mut [u32]) {
    let (pixels, _) = surface.pixels().as_chunks::<4>();
    for (word, px) in out.iter_mut().zip(pixels) {
        *word = u32::from(px[2]) << 16 | u32::from(px[1]) << 8 | u32::from(px[0]);
    }
}

/// The mode TAB moves to from `mode` in a list of `count`, wrapping at the
/// end, or `None` when there are no modes to move between.
fn next_mode(mode: usize, count: usize) -> Option<usize> {
    (count != 0).then(|| (mode + 1) % count)
}

/// A mode change in progress.
struct Swap {
    /// The scene coming in.
    into: Loaded,
    started: Instant,
    transition: Transition,
    /// Never zero, so the progress division is always defined.
    duration_ms: u32,
}

/// Read the mouse as a touch panel, and hand back whatever it meant.
///
/// A pointer that has left the window is a finger that has left the panel, and
/// cancels rather than lifting, so dragging off the edge cannot fire what it
/// started on.
fn pointer(
    window: &Window,
    finger: &mut Recognizer,
    was_down: &mut bool,
    now_us: u64,
) -> Option<Gesture> {
    let down = window.get_mouse_down(MouseButton::Left);
    // Discard, rather than clamp: a clamped position is a finger that slid
    // along the edge of a panel it is no longer on.
    let Some((x, y)) = window.get_mouse_pos(MouseMode::Discard) else {
        // Only a finger that was down has anything to cancel.
        return std::mem::take(was_down)
            .then(|| finger.feed(Touch::new(Point { x: 0, y: 0 }, Phase::Cancel, now_us)))
            .flatten();
    };

    let phase = match (down, *was_down) {
        (true, false) => Phase::Down,
        (true, true) => Phase::Move,
        (false, true) => Phase::Up,
        (false, false) => return None,
    };
    *was_down = down;
    let at = Point {
        x: x as i32,
        y: y as i32,
    };
    finger.feed(Touch::new(at, phase, now_us))
}

/// Do what a press on the menu called `name` asked for, as a display would:
/// a setting takes effect, a reset puts them all back, and a row named for a
/// drive mode asks for it, which is what comes back.
fn pressed_menu(menus: &mut [Menu], name: &str, rig: Option<&copilot::rig::Rig>) -> Option<usize> {
    let menu = menus.iter_mut().find(|m| m.name == name)?;
    menu.apply_config();
    let mode = rig.and_then(|r| menu.take_mode(&r.modes));
    if menu.take_action(copilot::menu::RESET) {
        copilot::cogware_can::config::reset_all();
        for menu in menus.iter_mut() {
            menu.load_config();
        }
    }
    mode
}

/// The first `menu` widget in `tree`, and which menu it shows.
///
/// The first rather than all of them: a scene with two menu widgets is showing
/// one menu in two places, and a pad drives what the author put first.
fn menu_widget(tree: &Tree) -> Option<(NodeId, String)> {
    (0..tree.len() as u32).find_map(|i| {
        let id = NodeId(i);
        match &tree.get(id)?.kind {
            Kind::Menu { menu, .. } => Some((id, menu.clone())),
            _ => None,
        }
    })
}

/// Bundle what the renderer needs. One place, so a new asset kind is one edit.
pub(crate) fn res<'a>(
    images: &'a ImageTable,
    anims: &'a AnimTable,
    fonts: &'a [Font<'a>],
    font: &'a Font<'a>,
    menus: &'a [Menu],
) -> Resources<'a> {
    Resources {
        images,
        anims,
        font,
        menus,
        fonts,
    }
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
