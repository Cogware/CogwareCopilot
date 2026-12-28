// SPDX-License-Identifier: GPL-3.0-only
//! Print that lights: a label, a line or a filled shape with a second colour
//! for when it is not lit.
//!
//! Kept beside the tree, as a shadow is, because most print has one colour.
//! The widget itself always holds the colour it is showing, so drawing one
//! costs what it did before; the two are exchanged when it goes on or off.

use crate::Color;

use super::super::{NodeId, Tree};

/// The two colours of a printed widget, and which it is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lit {
    /// Its colour while lit, which is the one its scene file calls `color`.
    pub color: Color,
    /// The colour a line's ramp ends on while lit. `color` for anything else.
    pub color_to: Color,
    /// Its colour while it is not lit, flat from end to end.
    pub off: Color,
    /// Whether it is lit.
    pub on: bool,
}

impl Lit {
    /// The unlit colour a widget lit in `color` has when its scene names
    /// none: the same hue a quarter as bright, and as opaque as it was.
    #[must_use]
    pub const fn dimmed(color: Color) -> Color {
        Color::rgba(color.r / 4, color.g / 4, color.b / 4, color.a)
    }

    /// The colours it shows when `on` or not: the near end and the far.
    #[must_use]
    pub const fn ink(self, on: bool) -> (Color, Color) {
        if on {
            (self.color, self.color_to)
        } else {
            (self.off, self.off)
        }
    }
}

impl Tree {
    /// The two colours `id` has, if it is print that lights.
    #[must_use]
    pub fn lit(&self, id: NodeId) -> Option<Lit> {
        let all = &self.lighting.printed;
        super::place(all, id).ok().map(|at| all[at].1)
    }

    /// Give `id` the unlit colour `off`, or a dimmed one of its own for
    /// `None`, and show it lit or not. `None` if `id` is not print.
    ///
    /// The colour the widget holds now is taken as its lit one.
    pub fn set_unlit(&mut self, id: NodeId, off: Option<Color>, on: bool) -> Option<()> {
        let shown = self.lit(id);
        let (color, color_to) = match shown {
            Some(lit) => (lit.color, lit.color_to),
            None => self.get(id)?.kind.ink()?,
        };
        let lit = Lit {
            color,
            color_to,
            off: off.unwrap_or(Lit::dimmed(color)),
            on,
        };
        if shown == Some(lit) {
            return Some(());
        }
        super::put(&mut self.lighting.printed, id, Some(lit));
        self.nodes.get_mut(id.0 as usize)?.kind.put_ink(lit.ink(on));
        self.touch(id)
    }

    /// Light `id` or put it out, marking it dirty if that changed. `None`
    /// if `id` has no unlit colour to go to.
    pub fn set_lit(&mut self, id: NodeId, on: bool) -> Option<()> {
        let at = super::place(&self.lighting.printed, id).ok()?;
        let lit = &mut self.lighting.printed[at].1;
        if lit.on == on {
            return Some(());
        }
        lit.on = on;
        let ink = lit.ink(on);
        self.nodes.get_mut(id.0 as usize)?.kind.put_ink(ink);
        self.touch(id)
    }
}
