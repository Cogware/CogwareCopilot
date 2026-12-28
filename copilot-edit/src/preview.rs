// SPDX-License-Identifier: GPL-3.0-only
//! Rendering a scene into an egui texture.
//!
//! The preview is drawn by `copilot` itself — the same [`compose_all`] the
//! simulator and a real panel call — so what the editor shows is what the
//! target renders, not an approximation of it. There is no second renderer to
//! keep in step, and no rebuild between editing a file and seeing it: the text
//! is re-parsed and re-composed on every change.

use std::path::Path;

use copilot::anim::Animator;
use copilot::asset::{AnimTable, Image, ImageTable};
use copilot::font::{Font, default_font};
use copilot::render::{Resources, compose_all};
use copilot::scene::{Binding, Hotspot, Shape};
use copilot::widget::{ROOT, Tree};
use copilot::{MemorySurface, PixelFormat, Size};

/// The colour of the selection outline and its handles.
///
/// Magenta for the same reason the missing-asset placeholder is: no scene
/// ever chooses it, so it cannot be mistaken for content.
const SELECTION: copilot::Color = copilot::Color::rgb(255, 0, 255);

/// A scene loaded and ready to draw, or the reason it could not be.
pub struct Preview {
    /// The widget tree, or `None` while the text does not parse.
    pub tree: Option<Tree>,
    /// Decoded still images.
    pub images: ImageTable,
    /// Decoded animations.
    pub clips: AnimTable,
    /// Declared property animations.
    pub anims: Animator,
    /// Widgets bound to gauges, resolved against the bus spec at load.
    pub bindings: Vec<Binding>,
    /// Widgets a finger can press, resolved against the tree at load.
    pub hotspots: Vec<Hotspot>,
    /// The CAN node the scene says it is for, if it says.
    pub node: Option<u8>,
    /// The outline of the panel the scene is drawn on.
    pub shape: Shape,
    /// Why the last load failed, for the status bar.
    pub error: Option<String>,
    /// Assets the scene asked for that could not be read.
    pub missing: Vec<String>,
    /// The font files the scene lists, as it wrote them, for a picker.
    pub font_files: Vec<String>,
    /// Each of those files' bytes, or the built-in atlas for one that could
    /// not be read, so a later font keeps its number.
    font_bytes: Vec<Vec<u8>>,
    /// The scene's own antialiasing setting, which the document root draws
    /// with unless it says otherwise.
    pub antialias: bool,
    font: Font<'static>,
    surface: MemorySurface,
    rgba: Vec<u8>,
}

impl Preview {
    /// A preview with no scene loaded.
    ///
    /// The surface is sized when a scene arrives, since only the scene knows
    /// how big it is.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tree: None,
            images: ImageTable::new(),
            clips: AnimTable::new(),
            anims: Animator::new(),
            bindings: Vec::new(),
            hotspots: Vec::new(),
            node: None,
            shape: Shape::Rect,
            error: None,
            missing: Vec::new(),
            font_files: Vec::new(),
            font_bytes: Vec::new(),
            antialias: false,
            font: default_font(),
            surface: MemorySurface::new(Size { w: 1, h: 1 }, PixelFormat::Bgrx8888),
            rgba: Vec::new(),
        }
    }

    /// Replace the scene from source text, resolving assets relative to `base`.
    ///
    /// A failure records the error and leaves the previous tree in place,
    /// because the text is half-written for most of the time it is typed in.
    pub fn load(&mut self, text: &str, base: &Path) {
        let doc = match copilot::scene::parse(text) {
            Ok(d) => d,
            Err(e) => {
                self.error = Some(format!("{e:?}"));
                return;
            }
        };
        let scene = match copilot::scene::build_scene(&doc) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(format!("{e:?}"));
                return;
            }
        };

        self.antialias = doc
            .get("antialias")
            .and_then(copilot::scene::Value::as_bool)
            .unwrap_or(false);
        self.missing.clear();
        self.images = ImageTable::new();
        for request in &scene.requests {
            match std::fs::read(base.join(request))
                .ok()
                .and_then(|b| copilot::asset::qoi::decode(&b).ok())
                .and_then(|(h, px)| Image::new(h.width, h.height, px))
            {
                Some(img) => self.images.push(img),
                None => {
                    self.missing.push(request.clone());
                    self.images.push_missing()
                }
            };
        }

        self.clips = AnimTable::new();
        for request in &scene.anim_requests {
            match std::fs::read(base.join(request))
                .ok()
                .and_then(|b| copilot::asset::gif::decode(&b).ok())
            {
                Some(a) => self.clips.push(a),
                None => {
                    self.missing.push(request.clone());
                    self.clips.push_missing()
                }
            };
        }

        self.font_bytes.clear();
        for request in &scene.font_requests {
            match std::fs::read(base.join(request)) {
                Ok(bytes) if Font::parse(&bytes).is_ok() => self.font_bytes.push(bytes),
                _ => {
                    self.missing.push(request.clone());
                    self.font_bytes.push(copilot::font::DEFAULT.to_vec());
                }
            }
        }
        self.font_files = scene.font_requests;

        let bounds = scene.tree.get(ROOT).map(|n| n.rect);
        if let Some(r) = bounds {
            self.surface = MemorySurface::new(
                Size {
                    w: r.size.w.max(1),
                    h: r.size.h.max(1),
                },
                PixelFormat::Bgrx8888,
            );
        }
        self.tree = Some(scene.tree);
        self.anims = scene.anims;
        self.bindings = scene.bindings;
        self.hotspots = scene.hotspots;
        self.node = scene.node;
        self.shape = scene.shape;
        self.error = None;
    }

    /// The font atlases the scene lists and this found, for sending to a
    /// display with it. What the preview draws built-in, the display will too.
    pub fn fonts(&self) -> Vec<crate::upload::Font> {
        let mut fonts: Vec<crate::upload::Font> = Vec::new();
        for (name, atlas) in self.font_files.iter().zip(&self.font_bytes) {
            if !self.missing.contains(name) && !fonts.iter().any(|f| f.name == *name) {
                fonts.push(crate::upload::Font {
                    name: name.clone(),
                    atlas: atlas.clone(),
                });
            }
        }
        fonts
    }

    /// The scene's own size, which is what the preview is scaled from and is
    /// known as soon as a scene loads.
    #[must_use]
    pub fn scene_size(&self) -> (u32, u32) {
        let s = copilot::Surface::size(&self.surface);
        (s.w, s.h)
    }

    /// Draw a one-pixel selection outline around `id`, with handles `grab`
    /// scene pixels in radius, after composing.
    ///
    /// Drawn onto the surface rather than as an egui overlay so it scales with
    /// the preview exactly as the scene does.
    fn outline(&mut self, id: copilot::widget::NodeId, grab: i32) {
        let Some(tree) = &self.tree else { return };
        let Some(r) = tree.absolute_rect(id) else {
            return;
        };
        copilot::render::stroke_rect(&mut self.surface, r, SELECTION);

        // The eight grab points, drawn at the size they are clickable at, so
        // the target a person aims for is the target they hit.
        let (w, h) = (r.size.w as i32, r.size.h as i32);
        for (ax, ay) in [
            (r.left(), r.top()),
            (r.left() + w / 2, r.top()),
            (r.right(), r.top()),
            (r.left(), r.top() + h / 2),
            (r.right(), r.top() + h / 2),
            (r.left(), r.bottom()),
            (r.left() + w / 2, r.bottom()),
            (r.right(), r.bottom()),
        ] {
            // Open in the middle: eight solid blocks round a small lamp
            // leave none of the lamp to look at.
            let rim = (grab / 4).max(1);
            for inset in 0..rim {
                let side = ((grab - inset) * 2).max(1) as u32;
                let handle = copilot::Rect::new(ax - grab + inset, ay - grab + inset, side, side);
                copilot::render::stroke_rect(&mut self.surface, handle, SELECTION);
            }
        }
    }

    /// Advance time, then draw. Returns the frame as RGBA for egui. `menus`
    /// are the rig's, for the scene's menu widgets to show.
    pub fn frame(
        &mut self,
        now_us: u64,
        delta_us: u64,
        selected: Option<copilot::widget::NodeId>,
        grab: i32,
        menus: &[copilot::menu::Menu],
    ) -> Option<(usize, usize, &[u8])> {
        let tree = self.tree.as_mut()?;
        self.anims.tick(tree, now_us);
        copilot::anim::tick_playback(tree, &self.clips, delta_us);
        // A trace steps on its own clock, not on the readings arriving.
        copilot::anim::tick_charts(tree, delta_us);

        // Parsing an atlas is reading its header, so doing it every frame
        // costs less than holding fonts that borrow from this struct would.
        let fonts: Vec<Font<'_>> = self
            .font_bytes
            .iter()
            .map(|bytes| Font::parse(bytes).unwrap_or_else(|_| default_font()))
            .collect();
        compose_all(
            &mut self.surface,
            tree,
            Resources {
                images: &self.images,
                anims: &self.clips,
                font: &self.font,
                menus,
                fonts: &fonts,
            },
        );
        tree.clear_damage();
        if let Some(id) = selected {
            self.outline(id, grab);
        }

        let w = self.surface.stride() / 4;
        let h = self.surface.pixels().len() / self.surface.stride().max(1);
        // egui wants RGBA; the surface holds what a real framebuffer would,
        // which is BGRX. Converting here rather than storing egui's layout
        // keeps the preview honest about the hardware path.
        self.rgba.clear();
        self.rgba.reserve(w * h * 4);
        for px in self.surface.pixels().as_chunks::<4>().0 {
            self.rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
        Some((w, h, &self.rgba))
    }
}

impl Default for Preview {
    fn default() -> Self {
        Self::new()
    }
}
