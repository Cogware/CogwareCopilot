// SPDX-License-Identifier: GPL-3.0-only
//! What makes a flat panel read as layers: the haze round something lit,
//! a shadow with a soft edge, and the dark inner edge of a window something
//! sits behind.

use crate::Color;

use super::super::{NodeId, Tree};

/// The furthest a glow or a soft edge may spread, in pixels.
pub const MAX_SPREAD: u32 = 200;

/// The depth effects one widget has. All zeros is none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Depth {
    /// How far the haze round the widget's lit parts spreads, in pixels.
    pub glow: u32,
    /// How strong that haze is at the widget's own edge, 0 to 255.
    pub glow_strength: u8,
    /// Whether the haze is all that is drawn of the widget: light lying on
    /// a surface, with nothing there to have cast it.
    pub glow_only: bool,
    /// How far the edge of the widget's shadow is softened, in pixels.
    pub soft: u32,
    /// How wide the dark inner edge of the widget is, in pixels: what a
    /// raised surround casts onto something set back behind it.
    pub sunk: u32,
    /// That edge's colour, where it is darkest.
    pub sunk_color: Color,
    /// The colour the haze is cast in, or `None` for each lit part's own.
    pub glow_color: Option<Color>,
    /// How far the haze is gathered in against what casts it, 0 to 255:
    /// bright at the shape with a faint tail out to the spread, as light
    /// through a fluorescent display's glass is. 0 is an even fade.
    pub glow_core: u8,
    /// How far a second, wide wash of light spreads round the widget's
    /// box, in pixels: what a lamp throws on the plate round it.
    pub spill: u32,
    /// How strong that wash is against the box's own edge: 255 is full
    /// strength, and up to 510 lifts the wash's faint outer part towards
    /// its brightest without making that any brighter.
    pub spill_strength: u16,
    /// The wash's colour, or `None` for the widget's own lit colour.
    pub spill_color: Option<Color>,
}

impl Depth {
    /// No effect at all.
    pub const NONE: Self = Self {
        glow: 0,
        glow_strength: 0,
        glow_only: false,
        soft: 0,
        sunk: 0,
        sunk_color: Color::TRANSPARENT,
        glow_color: None,
        glow_core: 0,
        spill: 0,
        spill_strength: 0,
        spill_color: None,
    };

    /// How far past the widget's box its light reaches: the further of its
    /// haze and its spill.
    #[must_use]
    pub fn reach(self) -> u32 {
        self.glow.max(self.spill)
    }
}

impl Tree {
    /// The depth effects `id` has.
    #[must_use]
    pub fn depth(&self, id: NodeId) -> Depth {
        let all = &self.lighting.depth;
        super::place(all, id).map_or(Depth::NONE, |at| all[at].1)
    }

    /// Give `id` these depth effects, replacing any it had.
    pub fn set_depth(&mut self, id: NodeId, depth: Depth) -> Option<()> {
        self.get(id)?;
        let depth = Depth {
            glow: depth.glow.min(MAX_SPREAD),
            soft: depth.soft.min(MAX_SPREAD),
            spill: depth.spill.min(MAX_SPREAD),
            ..depth
        };
        if self.depth(id) == depth {
            return Some(());
        }
        // Marked on both sides of the change, so a wider haze is painted
        // out as well as a narrower one painted in.
        self.touch(id);
        super::put(
            &mut self.lighting.depth,
            id,
            (depth != Depth::NONE).then_some(depth),
        );
        self.touch(id)
    }
}
