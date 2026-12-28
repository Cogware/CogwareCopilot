// SPDX-License-Identifier: GPL-3.0-only
//! Reading scenes and rigs off disk, which is the half of loading the core
//! crate cannot do for itself.

use std::path::Path;

use copilot::Size;
use copilot::anim::Animator;
use copilot::asset::{AnimTable, Image, ImageTable};
use copilot::font::{Font, default_font};
use copilot::rig::Rig;
use copilot::scene::{Binding, Hotspot};
use copilot::widget::{ROOT, Tree};

/// A scene and everything it needs to draw.
pub(crate) struct Loaded {
    pub(crate) tree: Tree,
    pub(crate) images: ImageTable,
    pub(crate) clips: AnimTable,
    /// The scene's own fonts, in the order it lists them.
    pub(crate) fonts: Vec<Font<'static>>,
    pub(crate) anims: Animator,
    /// The widgets a finger can press, which the mouse stands in for here.
    pub(crate) hotspots: Vec<Hotspot>,
    /// The widgets that show a reading, and how each takes it.
    pub(crate) bindings: Vec<Binding>,
    /// The CAN node the scene says it is for, which is how a rig finds the
    /// display it belongs to.
    pub(crate) node: Option<u8>,
}

/// Read and build a scene, resolving its asset paths beside the scene file.
///
/// An asset that fails to load still occupies its slot, so the scene draws
/// with a placeholder rather than refusing to open.
pub(crate) fn load(path: &Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read: {e}"))?;
    let doc = copilot::scene::parse(&text).map_err(|e| format!("{e:?}"))?;
    let scene = copilot::scene::build_scene(&doc).map_err(|e| format!("{e:?}"))?;

    let base = path.parent().unwrap_or(Path::new("."));
    let mut images = ImageTable::new();
    for request in &scene.requests {
        match load_image(&base.join(request)) {
            Some(img) => images.push(img),
            None => {
                // Without the slot every later image shifts down one and
                // widgets draw the wrong picture.
                eprintln!("  missing image: {request}");
                images.push_missing()
            }
        };
    }
    let mut clips = AnimTable::new();
    for request in &scene.anim_requests {
        match std::fs::read(base.join(request))
            .ok()
            .and_then(|b| copilot::asset::gif::decode(&b).ok())
        {
            Some(a) => clips.push(a),
            None => {
                eprintln!("  missing animation: {request}");
                clips.push_missing()
            }
        };
    }
    let fonts = scene
        .font_requests
        .iter()
        .map(|request| {
            load_font(&base.join(request)).unwrap_or_else(|| {
                // Without the slot every later font shifts down one.
                eprintln!("  missing font: {request}");
                default_font()
            })
        })
        .collect();
    Ok(Loaded {
        tree: scene.tree,
        images,
        clips,
        fonts,
        anims: scene.anims,
        hotspots: scene.hotspots,
        bindings: scene.bindings,
        node: scene.node,
    })
}

/// Decode one image file, or `None` if it cannot be read or is not QOI.
fn load_image(path: &Path) -> Option<Image> {
    let bytes = std::fs::read(path).ok()?;
    let (hdr, pixels) = copilot::asset::qoi::decode(&bytes).ok()?;
    Image::new(hdr.width, hdr.height, pixels)
}

/// Read one font atlas, or `None` if it cannot be read or is not one.
///
/// The bytes are leaked so the font can outlive this call: a few kilobytes
/// each time a scene is reloaded, in a tool that runs for an afternoon.
fn load_font(path: &Path) -> Option<Font<'static>> {
    let bytes: &'static [u8] = Box::leak(std::fs::read(path).ok()?.into_boxed_slice());
    Font::parse(bytes).ok()
}

/// Read and parse a rig file.
pub(crate) fn load_rig(path: &Path) -> Result<Rig, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    copilot::rig::parse(&text).map_err(|e| format!("{}: {e:?}", path.display()))
}

/// The size of the screen a scene describes, which is its root's.
pub(crate) fn screen(tree: &Tree) -> Result<Size, String> {
    Ok(tree.get(ROOT).ok_or("scene has no root")?.rect.size)
}

/// Load the scene the rig names for `mode` on the display at `node`.
pub(crate) fn scene_for_mode(
    rig: &Rig,
    node: u8,
    mode: usize,
    dir: &Path,
) -> Result<Loaded, String> {
    let name = rig.modes.get(mode).map_or("?", String::as_str);
    let path = rig
        .scene_path(node, mode)
        .ok_or_else(|| format!("no scene for node {node:#04x} in mode {name}"))?;
    load(&dir.join(path))
}
