// SPDX-License-Identifier: GPL-3.0-only
//! How far a leaning widget's rows slide, and so where its pixels land.
//!
//! Shared by the renderer, which slides them, and by the tree, which has to
//! say where a change to the widget shows: damage worked out from a second
//! copy of the rule would disagree with what was drawn.

use crate::Rect;
use crate::trig::{TURN, cos, sin};

use super::{Kind, Node, NodeId, Tree};

/// The steepest lean, in degrees either way.
pub const MAX_LEAN: i8 = 60;

/// Fractional bits of a row's sideways shift.
pub(crate) const FRAC: i32 = 8;

/// How many rows from the top of what is painted have the seams between
/// their runs closed, which makes a taller widget's pixels depend on how
/// much of it is painted.
pub(crate) const SEAM_ROWS: usize = 256;

/// The tangent of a lean of `degrees`, held to [`MAX_LEAN`], with [`FRAC`]
/// fractional bits.
pub(crate) fn tangent(degrees: i8) -> i32 {
    let brads = i32::from(degrees.clamp(-MAX_LEAN, MAX_LEAN)) * TURN / 360;
    // At most 60 degrees, where the cosine is a half and nowhere near zero.
    (sin(brads) << FRAC) / cos(brads)
}

/// The lean of one widget's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slant {
    /// The narrower box the widget is drawn upright in.
    pub upright: Rect,
    /// The row the shift is measured from, doubled so a row's centre is a
    /// whole number: the foot of the box when it leans right, the head when
    /// it leans left.
    foot2: i32,
    /// The tangent of the lean, with [`FRAC`] fractional bits.
    tan: i32,
}

impl Slant {
    /// The lean of what is drawn in `at` by `degrees`. `None` when there is
    /// no lean or no room for it.
    pub(crate) fn of(at: Rect, degrees: i8) -> Option<Self> {
        let tan = tangent(degrees);
        if tan == 0 {
            return None;
        }
        let taken = (i64::from(at.size.h) * i64::from(tan.abs()) + (1 << FRAC) - 1) >> FRAC;
        let width = i64::from(at.size.w) - taken;
        if width < 1 {
            return None;
        }
        Some(Self {
            upright: Rect::new(at.left(), at.top(), width as u32, at.size.h),
            foot2: if tan > 0 { at.bottom() } else { at.top() } * 2,
            tan,
        })
    }

    /// How far row `y` slides, with [`FRAC`] fractional bits.
    pub(crate) fn slide(self, y: i32) -> i32 {
        // Measured to the row's centre, in half rows.
        let away = (i64::from(self.foot2) - (2 * i64::from(y) + 1)).abs();
        (away * i64::from(self.tan.abs()) / 2) as i32
    }

    /// The box holding every pixel that `part` of the upright widget is
    /// slid onto.
    pub(crate) fn slid(self, part: Rect) -> Rect {
        if part.is_empty() {
            return part;
        }
        // The slide grows steadily away from the foot, so the rows at the
        // two ends of the part bound it.
        let (a, b) = (self.slide(part.top()), self.slide(part.bottom() - 1));
        let (least, most) = (a.min(b) >> FRAC, a.max(b) >> FRAC);
        // And one more: a part pixel is rounded up or blended into the next.
        let wider = (most - least + 1) as u32;
        Rect::new(
            part.left().saturating_add(least),
            part.top(),
            part.size.w.saturating_add(wider),
            part.size.h,
        )
    }
}

impl Slant {
    /// A box holding every pixel of the upright widget that is slid into
    /// `part`, and some beside them: what need be drawn to paint `part`.
    pub(crate) fn upright_of(self, part: Rect) -> Rect {
        if part.is_empty() {
            return part;
        }
        let (a, b) = (self.slide(part.top()), self.slide(part.bottom() - 1));
        let (least, most) = (a.min(b) >> FRAC, a.max(b) >> FRAC);
        // Two more either side: a run cut short here is given a soft end
        // it would not have had, and that must fall outside the part.
        Rect::new(
            part.left().saturating_sub(most.saturating_add(3)),
            part.top(),
            part.size.w.saturating_add((most - least) as u32 + 5),
            part.size.h,
        )
    }
}

impl Tree {
    /// How `node`, drawn at `absolute`, leans. `None` for one drawn as it
    /// stands, as a pointer is: it swings outside its box, so it has no box
    /// to lean within.
    fn slant(node: &Node, absolute: Rect) -> Option<Slant> {
        match node.kind {
            Kind::Needle { .. } => None,
            _ => Slant::of(absolute, node.lean),
        }
    }

    /// The box `node` is drawn upright in, which is the one the damage of a
    /// change to it is worked out for.
    pub(super) fn standing(&self, node: &Node) -> Rect {
        let absolute = self.absolute_of_opt(node.parent, node.rect);
        Self::slant(node, absolute).map_or(absolute, |s| s.upright)
    }

    /// Mark the parts of node `id` that a change touched, as worked out for
    /// it in the box it [stands](Self::standing) in.
    pub(super) fn mark_each(&mut self, id: NodeId, rects: &[Rect]) {
        let Some(node) = self.get(id) else { return };
        let all = self.absolute_of_opt(node.parent, node.rect);
        let slant = Self::slant(node, all);
        // Past the rows whose seams are closed a part repaint and a whole
        // one differ, so such a widget is only ever repainted whole.
        if slant.is_some() && all.size.h as usize > SEAM_ROWS {
            return self.mark(id, all);
        }
        for rect in rects {
            let slid = match slant {
                None => Some(*rect),
                Some(slant) if rect.contains_rect(slant.upright) => Some(all),
                Some(slant) => slant.slid(*rect).intersection(all),
            };
            if let Some(slid) = slid {
                self.mark(id, slid);
            }
        }
    }
}

#[cfg(test)]
mod tests;
