// SPDX-License-Identifier: GPL-3.0-only
//! The pictures reflections are made from, and where a change to what is
//! reflected shows.
//!
//! What a surface sees is drawn into a picture kept beside the tree, so a
//! repaint the reflection did not cause only lays it down again and a change
//! redraws only the part that changed. The memory is taken when a reflection
//! is added or changes size and never while a frame draws.

use alloc::vec::Vec;
use core::cell::RefCell;

use crate::{Rect, Size};

use super::kind::reflection::{MAX_BLUR, Reflection};
use super::turn::Pixel;
use super::{Kind, NodeId, Tree};

/// The most pixels one reflection has, at four bytes each. A larger one,
/// which is one over about half of a 2400 by 900 screen, is not drawn.
pub const MAX_REFLECTION_PIXELS: usize = 1 << 20;

/// What one reflection is made from.
#[derive(Clone, Debug)]
struct Slot {
    node: NodeId,
    /// What the picture is of on the screen: what the surface sees, and as
    /// far round it as softening reaches.
    of: Rect,
    taken: Taken,
}

/// A picture taken out of the tree for the length of one drawing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Taken {
    /// The picture, row by row; empty when there was no memory for it.
    pub pixels: Vec<Pixel>,
    /// How large it is.
    pub size: Size,
    /// The part of it to draw again before it is used.
    pub stale: Option<Rect>,
    /// Each column's running sum while the picture is softened.
    pub sums: Vec<[u16; 3]>,
}

impl Slot {
    /// Have `part` of the screen drawn again in the picture.
    fn spoil(&mut self, part: Rect) {
        if let Some(part) = part.intersection(self.of) {
            let within = part.translate(-self.of.left(), -self.of.top());
            let stale = &mut self.taken.stale;
            *stale = Some(stale.map_or(within, |s| s.union(within)));
        }
    }
}

/// Every reflection in a tree, behind a `RefCell` because composing borrows
/// the tree shared and still has to redraw a picture that has gone stale.
#[derive(Clone, Debug, Default)]
pub(super) struct Reflections(RefCell<Vec<Slot>>);

/// What the picture for `look` standing at `at` has to hold.
fn wanted(look: &Reflection, at: Rect) -> Rect {
    look.sees(at).inset(-(look.blur.min(MAX_BLUR) as i32))
}

impl Tree {
    /// Take the memory reflection `id` needs as it now stands, or give it
    /// back if that is no longer what `id` is.
    pub(super) fn fit_reflection(&mut self, id: NodeId) {
        let is = matches!(self.get(id).map(|n| &n.kind), Some(Kind::Reflection(_)));
        if !is && self.reflections.0.get_mut().is_empty() {
            return;
        }
        let now = match (self.get(id).map(|n| &n.kind), self.absolute_rect(id)) {
            (Some(Kind::Reflection(look)), Some(at)) => Some(wanted(look, at)),
            _ => None,
        };
        let slots = self.reflections.0.get_mut();
        let found = slots.iter().position(|s| s.node == id);
        let Some(of) = now else {
            if let Some(at) = found {
                slots.remove(at);
            }
            return;
        };
        let at = match found {
            Some(at) => at,
            None if slots.try_reserve(1).is_err() => return,
            None => {
                slots.push(Slot {
                    node: id,
                    of: Rect::ZERO,
                    taken: Taken::default(),
                });
                slots.len() - 1
            }
        };
        let slot = &mut slots[at];
        if slot.of == of {
            return;
        }
        slot.of = of;
        let taken = &mut slot.taken;
        taken.stale = Some(Rect::new(0, 0, of.size.w, of.size.h));
        if taken.size == of.size {
            return;
        }
        taken.size = of.size;
        (taken.pixels, taken.sums) = (Vec::new(), Vec::new());
        let (w, h) = (of.size.w as usize, of.size.h as usize);
        let need = w.saturating_mul(h);
        if need <= MAX_REFLECTION_PIXELS
            && taken.pixels.try_reserve_exact(need).is_ok()
            && taken.sums.try_reserve_exact(w).is_ok()
        {
            taken.pixels.resize(need, [0; 4]);
            taken.sums.resize(w, [0; 3]);
        }
    }

    /// Have all of reflection `id` drawn again, for a change to what it is
    /// of. Nothing for any other widget.
    pub(super) fn spoil_reflection(&mut self, id: NodeId) {
        let slots = self.reflections.0.get_mut();
        if let Some(slot) = slots.iter_mut().find(|s| s.node == id) {
            slot.spoil(slot.of);
        }
    }

    /// Mark `rect` of the screen to be repainted, and wherever a reflection
    /// shows it.
    pub(super) fn soil(&mut self, rect: Rect) {
        self.dirty.add(rect);
        for at in 0..self.reflections.0.get_mut().len() {
            let slot = &mut self.reflections.0.get_mut()[at];
            if !slot.of.intersects(rect) {
                continue;
            }
            slot.spoil(rect);
            let id = slot.node;
            let (Some(node), Some(own)) = (self.get(id), self.absolute_rect(id)) else {
                continue;
            };
            let Kind::Reflection(look) = &node.kind else {
                continue;
            };
            if let Some(shown) = look.shows(own, rect).intersection(own) {
                // Not back through here: no reflection shows another.
                self.dirty.add(self.held(id, shown));
            }
        }
    }

    /// Take the picture reflection `id`, standing on the screen at `at`, is
    /// made from. `None` when it has none, or has it out already.
    pub(crate) fn take_reflection(&self, id: NodeId, look: &Reflection, at: Rect) -> Option<Taken> {
        let mut slots = self.reflections.0.try_borrow_mut().ok()?;
        let slot = slots.iter_mut().find(|s| s.node == id)?;
        if slot.taken.pixels.is_empty() {
            return None;
        }
        let of = wanted(look, at);
        if slot.of != of {
            // Whatever holds it has moved it without its knowing. The size
            // is its own, and only changes by its being told.
            slot.of = of;
            slot.taken.stale = Some(Rect::new(0, 0, of.size.w, of.size.h));
        }
        Some(Taken {
            pixels: core::mem::take(&mut slot.taken.pixels),
            sums: core::mem::take(&mut slot.taken.sums),
            size: slot.taken.size,
            stale: slot.taken.stale.take(),
        })
    }

    /// Give back the picture [taken](Self::take_reflection) for `id`.
    pub(crate) fn put_reflection(&self, id: NodeId, taken: Taken) {
        let Ok(mut slots) = self.reflections.0.try_borrow_mut() else {
            return;
        };
        if let Some(slot) = slots.iter_mut().find(|s| s.node == id) {
            slot.taken = taken;
        }
    }

    /// Whether `id` is a reflection there is a picture for: not one too
    /// large, or that there was no memory for, which is not drawn.
    #[must_use]
    pub fn reflects(&self, id: NodeId) -> bool {
        self.reflections.0.try_borrow().is_ok_and(|slots| {
            slots
                .iter()
                .any(|s| s.node == id && !s.taken.pixels.is_empty())
        })
    }
}
