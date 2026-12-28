// SPDX-License-Identifier: GPL-3.0-only
//! A widget's shadow: the widget drawn again, moved, in one colour.
//!
//! Nothing here knows what any widget looks like. The widget is drawn by the
//! code that always draws it, into a surface that replaces every colour with
//! the shadow's, so a pointer, a row of digits and a ring each cast their own
//! shape and a new kind of widget casts one without being taught to.

use crate::surface::{HALF_COVERED, Primitive};
use crate::widget::shadow::glow::Effect;
use crate::widget::{Kind, NodeId, Tree};
use crate::{Caps, Color, PixelFormat, Rect, Size, Surface};

use super::glow::{Light, glow};
use super::{Resources, draw_kind};

/// The most pixels blended in one call.
const RUN_LEN: usize = 64;

/// A surface that paints one colour wherever it is asked to paint any, or
/// a faint copy of what it is asked to paint.
pub(super) struct Tint<'s, S: Surface + ?Sized> {
    inner: &'s mut S,
    color: Color,
    /// Whether the widget's own colours are kept, each as strong as it is
    /// bright: a haze comes off what is lit, not off a dark cell.
    haze: bool,
    /// Whether a haze is cast in `color` instead, still only as strong as
    /// what casts it is bright.
    recast: bool,
}

impl<S: Surface + ?Sized> Tint<'_, S> {
    /// The shadow's colour where the widget would have painted `drawn`: as
    /// clear as either of them is.
    fn ink(&self, drawn: Color) -> Color {
        if self.haze {
            let bright = u32::from(drawn.r.max(drawn.g).max(drawn.b));
            let alpha = u32::from(self.color.a) * u32::from(drawn.a) * bright / (255 * 255);
            let Color { r, g, b, .. } = if self.recast { self.color } else { drawn };
            return Color::rgba(r, g, b, alpha as u8);
        }
        let alpha = u32::from(self.color.a) * u32::from(drawn.a) / 255;
        Color::rgba(self.color.r, self.color.g, self.color.b, alpha as u8)
    }
}

impl<S: Surface + ?Sized> Surface for Tint<'_, S> {
    fn size(&self) -> Size {
        self.inner.size()
    }

    fn format(&self) -> PixelFormat {
        self.inner.format()
    }

    // A span the widget would have written solid is blended here unless the
    // shadow is solid too, which is what lets the face show through it.
    fn fill_span(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let ink = self.ink(color);
        if ink.is_opaque() {
            return self.inner.fill_span(x, y, count, ink);
        }
        if ink.is_transparent() {
            return;
        }
        let run = [ink; RUN_LEN];
        let mut done = 0;
        while done < count {
            let n = (count - done).min(RUN_LEN as u32);
            let at = x.saturating_add(done as i32);
            self.inner.blend_span(at, y, &run[..n as usize]);
            done += n;
        }
    }

    fn blit_span(&mut self, x: i32, y: i32, src: &[Color]) {
        self.blend_span(x, y, src);
    }

    fn blend_span(&mut self, x: i32, y: i32, src: &[Color]) {
        let mut run = [Color::TRANSPARENT; RUN_LEN];
        for (i, chunk) in src.chunks(RUN_LEN).enumerate() {
            for (slot, drawn) in run.iter_mut().zip(chunk) {
                *slot = self.ink(*drawn);
            }
            let at = x.saturating_add((i * RUN_LEN) as i32);
            self.inner.blend_span(at, y, &run[..chunk.len()]);
        }
    }

    fn blend_run(&mut self, x: i32, y: i32, count: u32, color: Color) {
        let ink = self.ink(color);
        self.inner.blend_run(x, y, count, ink);
    }

    fn draw_rect(&mut self, rect: Rect, color: Color) -> bool {
        let ink = self.ink(color);
        ink.is_transparent() || self.inner.draw_rect(rect, ink)
    }

    // Offered soft whenever the shadow is not solid: hardware that cannot
    // blend declines, and the spans above blend it instead.
    fn draw_primitive(&mut self, prim: Primitive, area: Rect, color: Color, aa: bool) -> bool {
        let ink = self.ink(color);
        ink.is_transparent()
            || self
                .inner
                .draw_primitive(prim, area, ink, aa || !ink.is_opaque())
    }

    fn draw_outline(&mut self, points: &[(f32, f32)], area: Rect, color: Color, aa: bool) -> bool {
        let ink = self.ink(color);
        ink.is_transparent()
            || self
                .inner
                .draw_outline(points, area, ink, aa || !ink.is_opaque())
    }

    fn present(&mut self, _damage: Option<Rect>) {}
}

/// A surface that paints through `surface` in `color`, or for a haze in
/// the widget's own colours at `color`'s alpha.
pub(super) fn tint<S: Surface + ?Sized>(surface: &mut S, color: Color, haze: bool) -> Tint<'_, S> {
    Tint {
        inner: surface,
        color,
        haze,
        recast: false,
    }
}

impl<S: Surface + ?Sized> Tint<'_, S> {
    /// Have a haze cast in the tint's own colour when `recast`, in place
    /// of the colours of what casts it.
    pub(super) fn recast(mut self, recast: bool) -> Self {
        self.recast = recast;
        self
    }
}

/// Draw what lies under node `id` drawn at `at`: its shadow, then the haze
/// off its lit parts, each leaning as the widget does.
pub(super) fn under<S: Surface + ?Sized>(
    surface: &mut S,
    tree: &Tree,
    id: NodeId,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
) {
    let Some(node) = tree.get(id) else { return };
    let depth = tree.depth(id);
    // A surface that cannot blend paints only what is at least half there,
    // which a light this faint is nowhere: its picture need not be made.
    let blends = surface.caps().contains(Caps::READ_BACK);
    let unseen = |alpha: u8| !blends && alpha < HALF_COVERED;
    if let (Some(shadow), Some((dx, dy))) = (tree.shadow(id), tree.shadow_offset(id)) {
        let fallen = at.translate(dx, dy);
        if depth.soft == 0 {
            // A hard shadow is the widget's own shapes, which hardware can
            // be handed as they are.
            let mut ink = tint(surface, shadow.color, false);
            super::lean::draw(
                &mut ink, &node.kind, node.lean, fallen, clip, res, antialias,
            );
        } else if !unseen(shadow.color.a) {
            let light = Light {
                effect: Effect::Shadow,
                spread: depth.soft,
                color: shadow.color,
                recast: false,
                core: 0,
            };
            glow(surface, tree, id, fallen, clip, res, antialias, light);
        }
    }
    // What the widget is lit in, where one colour says: a lamp's by its
    // level, and a panel's own.
    let lit = match node.kind {
        Kind::Led {
            color, off, level, ..
        } => Some(super::gradient::mix(
            off,
            color,
            (level.clamp(0.0, 1.0) * 255.0) as i32,
            255,
        )),
        Kind::Panel { background } => Some(background),
        _ => None,
    };
    if depth.spill > 0 && !unseen(depth.spill_strength.min(255) as u8) {
        // As strong as a lamp is bright, so its wash comes and goes with
        // whatever lights it. Anything else is as lit as it will ever be.
        let ink = depth.spill_color.or(lit).unwrap_or(Color::WHITE);
        let lamp = match node.kind {
            Kind::Led { .. } => lit.unwrap_or(ink),
            _ => ink,
        };
        let strength = depth.spill_strength;
        super::pool::cast(surface, at, clip, depth.spill, lamp, ink, strength);
    }
    if depth.glow == 0 || depth.glow_strength == 0 || unseen(depth.glow_strength) {
        return;
    }
    // A plain rectangle's haze is worked out rather than blurred, which
    // costs no picture however far it spreads.
    if let (Some(color), true) = (lit, crate::widget::shadow::glow::is_plain(&node.kind)) {
        let ink = depth.glow_color.unwrap_or(color);
        let (spread, strength) = (depth.glow, depth.glow_strength);
        return super::pool::cast(surface, at, clip, spread, color, ink, strength.into());
    }
    let Color { r, g, b, .. } = depth.glow_color.unwrap_or(Color::BLACK);
    let light = Light {
        effect: Effect::Haze,
        spread: depth.glow,
        color: Color::rgba(r, g, b, depth.glow_strength),
        recast: depth.glow_color.is_some(),
        core: depth.glow_core,
    };
    glow(surface, tree, id, at, clip, res, antialias, light);
}

/// Draw the shadow of `kind` as it would be drawn at `at`, in `color`,
/// clipped to `clip`.
///
/// `at` is where the shadow falls, already moved from the widget.
pub fn cast<S: Surface + ?Sized>(
    surface: &mut S,
    kind: &Kind,
    at: Rect,
    clip: Rect,
    res: Resources<'_>,
    antialias: bool,
    color: Color,
) {
    if color.is_transparent() {
        return;
    }
    let mut tint = tint(surface, color, false);
    draw_kind(&mut tint, kind, at, clip, res, antialias);
}

#[cfg(test)]
mod tests;
