// SPDX-License-Identifier: GPL-3.0-only
//! Drawing a bezel, a dial face or a piece of metal once, for a backend that
//! keeps textures.
//!
//! Each is shaded a pixel at a time and never changes, which is the worst
//! thing to hand hardware as spans every frame and the best thing to hand it
//! as one picture. A backend that takes the picture draws it as a quad; one
//! that does not gets the spans, exactly as before.

use alloc::vec;
use alloc::vec::Vec;

use crate::surface::TextureId;
use crate::widget::{Kind, NodeId, ROOT, Tree};
use crate::{Color, PixelFormat, Rect, Size, Surface};

/// The most pixels one face is drawn into: a dial 1024 across, which is four
/// megabytes for as long as the upload takes. A larger one stays on spans.
const MAX_FACE_PIXELS: u64 = 1 << 20;

/// A surface that keeps colours as they are given, alpha included.
struct Sheet {
    pixels: Vec<Color>,
    size: Size,
}

impl Sheet {
    fn row(&mut self, x: i32, y: i32, len: usize) -> Option<&mut [Color]> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        let w = self.size.w as usize;
        let start = y.checked_mul(w)?.checked_add(x)?;
        self.pixels
            .get_mut(start..start + len.min(w.saturating_sub(x)))
    }
}

impl Surface for Sheet {
    fn size(&self) -> Size {
        self.size
    }

    fn format(&self) -> PixelFormat {
        PixelFormat::Bgrx8888
    }

    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        if let Some(row) = self.row(x, y, count as usize) {
            row.fill(color);
        }
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        if let Some(row) = self.row(x, y, src.len()) {
            let n = row.len();
            row.copy_from_slice(&src[..n]);
        }
    }

    // Kept, not composited: a face is drawn once onto nothing, and the soft
    // edge's alpha is what the backend blends with when it draws the picture.
    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.blit_span(x, y, src);
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

/// The picture of `kind` at `size`, if it is a face small enough to draw.
fn face(kind: &Kind, size: Size, antialias: bool) -> Option<Vec<Color>> {
    let area = u64::from(size.w) * u64::from(size.h);
    if area == 0 || area > MAX_FACE_PIXELS {
        return None;
    }
    let mut sheet = Sheet {
        pixels: vec![Color::TRANSPARENT; area as usize],
        size,
    };
    let at = Rect::new(0, 0, size.w, size.h);
    match kind {
        Kind::Bezel(look) => super::mech::bezel(&mut sheet, at, at, look, antialias),
        Kind::Dial(look) => super::mech::dial(&mut sheet, at, at, look, antialias),
        Kind::Metal(look) => super::metal::metal(&mut sheet, at, at, look, antialias),
        _ => return None,
    }
    Some(sheet.pixels)
}

/// Call `each` with every bezel and dial under `id`, and the antialiasing it
/// draws with.
fn faces(
    tree: &Tree,
    id: NodeId,
    inherited: bool,
    each: &mut dyn FnMut(NodeId, &Kind, Size, bool),
) {
    let Some(node) = tree.get(id) else { return };
    let antialias = node.antialias.unwrap_or(inherited);
    if matches!(node.kind, Kind::Bezel(_) | Kind::Dial(_) | Kind::Metal(_)) {
        each(id, &node.kind, node.rect.size, antialias);
    }
    for &child in &node.children {
        faces(tree, child, antialias, each);
    }
}

/// Offer every bezel, dial and piece of metal in `tree` to the backend as a picture to keep,
/// returning how many it took.
///
/// Call it once when a scene loads, never inside a frame: it allocates. A
/// face whose look or size changes afterwards must be offered again, because
/// the backend goes on drawing the picture it holds.
pub fn upload_faces<S: Surface + ?Sized>(surface: &mut S, tree: &Tree) -> u32 {
    let mut taken = 0;
    faces(tree, ROOT, false, &mut |id, kind, size, antialias| {
        let Some(pixels) = face(kind, size, antialias) else {
            return;
        };
        if surface.upload(TextureId::Face { node: id.0 }, &pixels, size.w, size.h) {
            taken += 1;
        }
    });
    taken
}

/// Release everything [`upload_faces`] offered for `tree`.
pub fn release_faces<S: Surface + ?Sized>(surface: &mut S, tree: &Tree) {
    faces(tree, ROOT, false, &mut |id, _, _, _| {
        surface.release(TextureId::Face { node: id.0 });
    });
}

/// Draw the face of node `id` from the picture the backend holds, returning
/// whether it held one.
pub(super) fn draw<S: Surface + ?Sized>(surface: &mut S, id: NodeId, at: Rect, clip: Rect) -> bool {
    let Some(area) = at.intersection(clip).and_then(|a| super::clip(surface, a)) else {
        // Nothing of it is on show, which is drawn already.
        return true;
    };
    surface.draw_texture(TextureId::Face { node: id.0 }, at, area)
}

#[cfg(test)]
mod tests;
