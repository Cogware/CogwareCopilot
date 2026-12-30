// SPDX-License-Identifier: GPL-3.0-only
//! Where the light is, and which widgets cast a shadow from it.
//!
//! Kept beside the tree rather than on each node, as a fade is: most widgets
//! cast nothing. A shadow is the widget drawn again in one colour, moved
//! directly away from the light, so whatever marks the widget dirty marks the
//! same rectangle moved by as much.

use alloc::vec::Vec;

use crate::trig::{ONE, TURN, cos, sin};
use crate::{Color, Rect};

use super::{NodeId, Tree};

mod depth;
pub(crate) mod glow;
mod print;
pub use depth::{Depth, MAX_SPREAD};
pub use glow::{GLOW_CACHE_CELLS, MAX_GLOW_CELLS};
pub use print::Lit;

/// Where the light sits unless a scene says otherwise: the top-left, in
/// degrees clockwise from twelve o'clock.
pub const DEFAULT_LIGHT: i32 = 315;

/// The furthest a shadow may fall, in pixels.
pub const MAX_DISTANCE: u32 = 256;

/// The shadow one widget casts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    /// How far from the widget it falls, in pixels.
    pub distance: u32,
    /// Its colour, the alpha being how much of what is behind it shows.
    pub color: Color,
}

/// The light and the shadows cast from it.
#[derive(Clone, Debug)]
pub struct Lighting {
    light: i32,
    /// In node order, as `depth` is: every node is asked for both each time
    /// any part of the screen is repainted, which a search of an unordered
    /// list makes the cost of a frame in a scene with many of either.
    cast: Vec<(NodeId, Shadow)>,
    depth: Vec<(NodeId, Depth)>,
    /// The print that has a second colour to go to when it is not lit.
    printed: Vec<(NodeId, Lit)>,
    glows: glow::Glows,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            light: DEFAULT_LIGHT,
            cast: Vec::new(),
            depth: Vec::new(),
            printed: Vec::new(),
            glows: glow::Glows::default(),
        }
    }
}

/// Where `id`'s entry is in `list`, which is in node order, or where it
/// would go.
fn place<T>(list: &[(NodeId, T)], id: NodeId) -> Result<usize, usize> {
    list.binary_search_by_key(&id, |(node, _)| *node)
}

/// Give `id` the entry `value` in `list`, keeping it in node order, or take
/// its entry away.
fn put<T>(list: &mut Vec<(NodeId, T)>, id: NodeId, value: Option<T>) {
    match (place(list, id), value) {
        (Ok(at), Some(value)) => list[at].1 = value,
        (Ok(at), None) => {
            list.remove(at);
        }
        (Err(at), Some(value)) => list.insert(at, (id, value)),
        (Err(_), None) => {}
    }
}

/// The direction from a widget towards a light at `degrees` clockwise from
/// twelve o'clock, as a vector [`ONE`] long with y running down the screen.
#[must_use]
pub fn toward(degrees: i32) -> (i32, i32) {
    // The table counts from three o'clock, a quarter turn on from twelve.
    let brads = (i64::from(degrees.rem_euclid(360)) - 90) * i64::from(TURN) / 360;
    (cos(brads as i32), sin(brads as i32))
}

impl Tree {
    /// Where the light sits, in degrees clockwise from twelve o'clock.
    #[must_use]
    pub fn light(&self) -> i32 {
        self.lighting.light
    }

    /// Move the light, marking everything dirty. A bezel and a dial carry the
    /// direction they were built with and do not follow.
    pub fn set_light(&mut self, degrees: i32) {
        if self.lighting.light != degrees {
            self.lighting.light = degrees;
            self.touch(super::ROOT);
            // A turned widget's picture has its shadow in it.
            self.touch_turned();
        }
    }

    /// The shadow `id` casts, if it casts one.
    #[must_use]
    pub fn shadow(&self, id: NodeId) -> Option<Shadow> {
        let cast = &self.lighting.cast;
        place(cast, id).ok().map(|at| cast[at].1)
    }

    /// Give `id` a shadow, or take it away with `None` or a distance of zero.
    pub fn set_shadow(&mut self, id: NodeId, shadow: Option<Shadow>) -> Option<()> {
        self.get(id)?;
        let shadow = shadow
            .filter(|s| s.distance > 0 && !s.color.is_transparent())
            .map(|s| Shadow {
                distance: s.distance.min(MAX_DISTANCE),
                ..s
            });
        if self.shadow(id) == shadow {
            return Some(());
        }
        // Marked on both sides of the change, so the old shadow is painted
        // out and the new one painted in.
        self.touch(id);
        put(&mut self.lighting.cast, id, shadow);
        self.touch(id)
    }

    /// How far `id`'s shadow is moved from it, across and down, in pixels.
    #[must_use]
    pub fn shadow_offset(&self, id: NodeId) -> Option<(i32, i32)> {
        let distance = i64::from(self.shadow(id)?.distance);
        let (x, y) = toward(self.lighting.light);
        // Away from the light, and to the nearest pixel either way.
        let fall = |v: i32| {
            ((-i64::from(v) * distance * 2 + i64::from(ONE)).div_euclid(2 * i64::from(ONE))) as i32
        };
        Some((fall(x), fall(y)))
    }

    /// Mark `rect` of node `id` dirty, and where its shadow of that falls.
    pub(super) fn mark(&mut self, id: NodeId, rect: Rect) {
        self.fit_reflection(id);
        // A haze and a soft edge both paint past what casts them.
        let depth = self.depth(id);
        if self.turns_any() {
            // A turned widget's light turns with it, so it is the lit
            // part that is followed onto the screen.
            let lit = rect.inset(-(depth.reach() as i32));
            let lit = self.turned(id, lit);
            let shown = self.held(id, lit);
            self.soil(shown);
            if let Some((dx, dy)) = self.shadow_offset(id) {
                let fallen = rect.translate(dx, dy).inset(-(depth.soft as i32));
                let fallen = self.turned(id, fallen);
                let shown = self.held(id, fallen);
                self.soil(shown);
            }
            return self.refit(id, depth, rect);
        }
        let shown = self.held(id, rect);
        self.soil(shown.inset(-(depth.reach() as i32)));
        if let Some((dx, dy)) = self.shadow_offset(id) {
            self.soil(shown.translate(dx, dy).inset(-(depth.soft as i32)));
        }
        self.refit(id, depth, rect);
    }

    /// Mark a node dirty without changing it.
    ///
    /// For a widget whose appearance depends on state the tree does not own,
    /// such as a `menu` widget when the rig's menu moves under it.
    pub fn touch(&mut self, id: NodeId) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        let absolute = self.absolute_of_opt(node.parent, node.rect);
        self.mark(id, absolute.inset(-(node.kind.overhang() as i32)));
        Some(())
    }
}
