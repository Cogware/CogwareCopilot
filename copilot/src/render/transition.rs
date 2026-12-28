// SPDX-License-Identifier: GPL-3.0-only
//! Moving from one scene to another over time.
//!
//! A mode change swaps whole scenes, and swapping them between one frame and
//! the next is abrupt. Every transition here is a clip and an offset over two
//! ordinary tree walks, so none of them needs a second buffer to composite in
//! — which is what makes them affordable on a target that has no spare
//! framebuffer to give.

use crate::widget::Tree;
use crate::{Caps, Rect, Surface};

use super::draw::clamp01;
use super::{Resources, compose_all, compose_moved};

/// Which edge the incoming scene arrives from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    /// From the left edge, moving right.
    Left,
    /// From the right edge, moving left.
    Right,
    /// From the top edge, moving down.
    Up,
    /// From the bottom edge, moving up.
    Down,
}

/// How one scene gives way to the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Transition {
    /// Straight swap, with no intermediate frame.
    #[default]
    Cut,
    /// Both scenes move together, the new one pushing the old off.
    Slide(Edge),
    /// Neither scene moves; the new one is uncovered from `Edge` across.
    Wipe(Edge),
    /// The old scene fades out as the new one fades in.
    ///
    /// The only transition needing a second full-size buffer, because both
    /// scenes have to exist at once to be blended. A backend that does not
    /// claim [`Caps::SCRATCH`] gets a [`Cut`](Self::Cut) instead.
    CrossFade,
}

impl Transition {
    /// The name a rig file uses, as `"slide-left"` or `"cut"`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let (kind, edge) = match name.split_once('-') {
            Some((k, e)) => (k, Some(e)),
            None => (name, None),
        };
        let edge = match edge {
            Some("left") => Some(Edge::Left),
            Some("right") => Some(Edge::Right),
            Some("up") => Some(Edge::Up),
            Some("down") => Some(Edge::Down),
            Some(_) => return None,
            None => None,
        };
        match (kind, edge) {
            ("cut", None) => Some(Self::Cut),
            ("crossfade", None) => Some(Self::CrossFade),
            ("slide", Some(e)) => Some(Self::Slide(e)),
            ("wipe", Some(e)) => Some(Self::Wipe(e)),
            _ => None,
        }
    }
}

/// Draw the frame `t` of the way from `from` to `to`, repainting both trees
/// in full; `t` is clamped to `0.0..=1.0` and NaN is treated as zero.
///
/// Each tree brings its own [`Resources`], because an image or animation
/// index means nothing across two scenes.
pub fn transition<S: Surface + ?Sized>(
    surface: &mut S,
    from: &Tree,
    from_res: Resources<'_>,
    to: &Tree,
    to_res: Resources<'_>,
    kind: Transition,
    t: f32,
) {
    let t = clamp01(t);
    let size = surface.size();
    let (w, h) = (size.w as i32, size.h as i32);
    let full = Rect::new(0, 0, size.w, size.h);

    match kind {
        Transition::Cut => cut(surface, from, from_res, to, to_res, t),
        Transition::Slide(edge) => {
            let (dx, dy) = match edge {
                Edge::Left => (moved(w, t), 0),
                Edge::Right => (-moved(w, t), 0),
                Edge::Up => (0, moved(h, t)),
                Edge::Down => (0, -moved(h, t)),
            };
            // The outgoing scene is pushed by the full extent so the pair
            // always covers the surface with no seam between them.
            compose_moved(surface, from, from_res, dx, dy, full);
            let (bx, by) = match edge {
                Edge::Left => (dx - w, 0),
                Edge::Right => (dx + w, 0),
                Edge::Up => (0, dy - h),
                Edge::Down => (0, dy + h),
            };
            compose_moved(surface, to, to_res, bx, by, full);
        }
        Transition::CrossFade => {
            // A board with no second buffer cuts rather than fading, which is
            // the whole of what not implementing `with_scratch` costs.
            if !surface.caps().contains(Caps::SCRATCH) {
                cut(surface, from, from_res, to, to_res, t);
                return;
            }
            // The incoming scene goes to the front buffer and the outgoing one
            // is blended back over it, so the pair sums to one whole picture at
            // every `t`.
            compose_all(surface, to, to_res);
            let alpha = ((1.0 - t) * 255.0) as u8;
            let mut paint_from = |s: &mut dyn Surface| compose_all(s, from, from_res);
            // A backend that claimed the capability and then declines leaves
            // the incoming scene drawn: a cut one frame early rather than a
            // half-blended frame, so the answer needs no handling.
            let _ = surface.with_scratch(alpha, &mut paint_from);
        }
        Transition::Wipe(edge) => {
            let (front, back) = wipe_bands(edge, w, h, t);
            if !back.is_empty() {
                compose_moved(surface, from, from_res, 0, 0, back);
            }
            if !front.is_empty() {
                compose_moved(surface, to, to_res, 0, 0, front);
            }
        }
    }
}

/// The old scene until `t` reaches one, then the new: a cut has no
/// intermediate state.
fn cut<S: Surface + ?Sized>(
    surface: &mut S,
    from: &Tree,
    from_res: Resources<'_>,
    to: &Tree,
    to_res: Resources<'_>,
    t: f32,
) {
    if t >= 1.0 {
        compose_all(surface, to, to_res);
    } else {
        compose_all(surface, from, from_res);
    }
}

/// How far a scene has travelled across `extent` at `t`.
fn moved(extent: i32, t: f32) -> i32 {
    (extent as f32 * t) as i32
}

/// The band the new scene occupies, and the band the old one keeps.
fn wipe_bands(edge: Edge, w: i32, h: i32, t: f32) -> (Rect, Rect) {
    let across = moved(w, t);
    let down = moved(h, t);
    match edge {
        Edge::Left => (
            Rect::new(0, 0, across as u32, h as u32),
            Rect::new(across, 0, (w - across) as u32, h as u32),
        ),
        Edge::Right => (
            Rect::new(w - across, 0, across as u32, h as u32),
            Rect::new(0, 0, (w - across) as u32, h as u32),
        ),
        Edge::Up => (
            Rect::new(0, 0, w as u32, down as u32),
            Rect::new(0, down, w as u32, (h - down) as u32),
        ),
        Edge::Down => (
            Rect::new(0, h - down, w as u32, down as u32),
            Rect::new(0, 0, w as u32, (h - down) as u32),
        ),
    }
}

#[cfg(test)]
mod tests_support;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod crossfade_tests;
