// SPDX-License-Identifier: GPL-3.0-only
//! A widget turned about the centre of its box: by how much, the picture it
//! is turned from, and where its pixels land.
//!
//! A lean slides rows and needs nothing kept; a turn moves every pixel to
//! somewhere between four others, so the widget is drawn upright into a
//! picture kept beside the tree and the picture is turned onto the screen.
//! The memory is taken when a widget is told to turn or changes size and
//! never while a frame draws. The geometry is shared by the renderer, which
//! turns the picture, and the tree, which has to say where a change shows.

use alloc::vec::Vec;
use core::cell::RefCell;

use crate::trig::{ONE, TURN, cos, sin};
use crate::{Rect, Size};

use super::{NodeId, Tree};

/// The most pixels one turned widget's picture has, at four bytes each. A
/// widget larger than that with its haze is drawn as it stands.
pub const MAX_TURN_PIXELS: usize = 1 << 19;

/// How a widget is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Whole degrees, clockwise.
    pub degrees: i16,
    /// Whether everything inside the widget turns with it, as one picture,
    /// in which case nothing inside is drawn past the widget's box.
    pub contents: bool,
}

impl Turn {
    /// Whether this leaves the widget as it stands.
    #[must_use]
    pub fn is_none(self) -> bool {
        self.degrees % 360 == 0
    }
}

/// One pixel of a picture: red, green and blue, each multiplied by the
/// alpha, and the alpha.
pub(crate) type Pixel = [u8; 4];

/// A turn about the centre of one box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spin {
    /// The centre, doubled so the middle of an odd box is a whole number.
    pub centre2: (i32, i32),
    /// The sine and cosine of the angle, scaled by [`ONE`].
    pub sin: i32,
    /// See `sin`.
    pub cos: i32,
}

impl Spin {
    /// The turn of what is drawn in `at` by `degrees`.
    pub(crate) fn of(at: Rect, degrees: i16) -> Self {
        let degrees = i32::from(degrees).rem_euclid(360);
        let brads = degrees * TURN / 360;
        let (w, h) = (at.size.w as i32, at.size.h as i32);
        // A quarter turn of a box an odd number wider than it is tall would
        // put every pixel half way between two; half a pixel off centre it
        // lands on them.
        let nudge = i32::from(degrees % 180 == 90 && (w - h) % 2 != 0);
        Self {
            centre2: (
                at.left().saturating_mul(2).saturating_add(w + nudge),
                at.top().saturating_mul(2).saturating_add(h + nudge),
            ),
            sin: sin(brads),
            cos: cos(brads),
        }
    }

    /// The box holding every pixel that `part` is turned onto, and one more
    /// all round for the pixels it is spread between.
    pub(crate) fn bounds(self, part: Rect) -> Rect {
        if part.is_empty() {
            return part;
        }
        let (cx, cy) = (i64::from(self.centre2.0), i64::from(self.centre2.1));
        let (sin, cos) = (i64::from(self.sin), i64::from(self.cos));
        let xs = [
            2 * i64::from(part.left()) - cx,
            2 * i64::from(part.right()) - cx,
        ];
        let ys = [
            2 * i64::from(part.top()) - cy,
            2 * i64::from(part.bottom()) - cy,
        ];
        let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
        for x in xs {
            for y in ys {
                let (u, v) = (x * cos - y * sin, x * sin + y * cos);
                lo = (lo.0.min(u), lo.1.min(v));
                hi = (hi.0.max(u), hi.1.max(v));
            }
        }
        // Back from doubled coordinates scaled by ONE, rounded outwards.
        let unit = 2 * i64::from(ONE);
        let down = |v: i64, c: i64| (v + c * i64::from(ONE)).div_euclid(unit) - 1;
        let up = |v: i64, c: i64| -(-(v + c * i64::from(ONE))).div_euclid(unit) + 1;
        let (left, top) = (down(lo.0, cx), down(lo.1, cy));
        let (right, bottom) = (up(hi.0, cx), up(hi.1, cy));
        let whole = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let long = |v: i64| v.clamp(0, i64::from(u32::MAX)) as u32;
        Rect::new(
            whole(left),
            whole(top),
            long(right - left),
            long(bottom - top),
        )
    }
}

/// The picture one turned widget is drawn into.
#[derive(Clone, Debug)]
struct Slot {
    node: NodeId,
    /// Where the widget stood on the screen when the picture was sized.
    at: Rect,
    /// How far past the widget's box the picture reaches on every side.
    pad: u32,
    /// The picture, row by row; empty when there was no memory for it.
    pixels: Vec<Pixel>,
    /// The part of the picture to draw again, measured from its corner.
    stale: Option<Rect>,
}

impl Slot {
    fn size(&self) -> Size {
        Size {
            w: self.at.size.w.saturating_add(2 * self.pad),
            h: self.at.size.h.saturating_add(2 * self.pad),
        }
    }

    /// Everything the picture holds, where it would be on the screen.
    fn reach(&self) -> Rect {
        self.at.inset(-(self.pad as i32))
    }

    /// Have `part` of the screen drawn again in the picture.
    fn spoil(&mut self, part: Rect) {
        let all = self.reach();
        let within = part.translate(all.left().wrapping_neg(), all.top().wrapping_neg());
        self.stale = Some(self.stale.map_or(within, |s| s.union(within)));
    }
}

/// A picture taken out of the tree for the length of one widget's drawing.
pub(crate) struct Taken {
    /// The picture, row by row.
    pub pixels: Vec<Pixel>,
    /// How large it is.
    pub size: Size,
    /// How far past the widget's box it reaches on every side.
    pub pad: u32,
    /// The part of it to draw again before it is used.
    pub stale: Option<Rect>,
}

/// Every turn in a tree, in node order, and the pictures they are made
/// from: behind a `RefCell` because composing borrows the tree shared and
/// still has to draw a picture that has gone stale.
#[derive(Clone, Debug, Default)]
pub(super) struct Turns {
    list: Vec<(NodeId, Turn)>,
    pictures: RefCell<Vec<Slot>>,
}

impl Tree {
    /// How `id` is turned.
    #[must_use]
    pub fn turn(&self, id: NodeId) -> Turn {
        let all = &self.turns.list;
        if all.is_empty() {
            return Turn::default();
        }
        all.binary_search_by_key(&id, |(node, _)| *node)
            .map_or(Turn::default(), |at| all[at].1)
    }

    /// Whether any widget in the tree is turned.
    pub(super) fn turns_any(&self) -> bool {
        !self.turns.list.is_empty()
    }

    /// Turn `id` as `turn` says, marking where it was and where it is now
    /// dirty if that is a change.
    pub fn set_turn(&mut self, id: NodeId, turn: Turn) -> Option<()> {
        self.get(id)?;
        if self.turn(id) == turn {
            return Some(());
        }
        self.touch(id)?;
        let all = &mut self.turns.list;
        match all.binary_search_by_key(&id, |(node, _)| *node) {
            Ok(at) if turn == Turn::default() => {
                all.remove(at);
            }
            Ok(at) => all[at].1 = turn,
            Err(at) => all.insert(at, (id, turn)),
        }
        let slots = self.turns.pictures.get_mut();
        if turn.is_none() {
            slots.retain(|s| s.node != id);
        } else if let Some(slot) = slots.iter_mut().find(|s| s.node == id) {
            // Sized again by the mark that follows, and drawn again whole.
            slot.pad = u32::MAX;
        }
        self.touch(id)
    }

    /// Have every turned widget drawn again, for a change to all of them
    /// that none of them made.
    pub(super) fn touch_turned(&mut self) {
        for at in 0..self.turns.list.len() {
            self.touch(self.turns.list[at].0);
        }
    }

    /// How far past its box the picture of `id` has to reach: its haze, its
    /// shadow and whatever its kind draws outside the box.
    fn turn_pad(&self, id: NodeId) -> u32 {
        let depth = self.depth(id);
        let fallen = self.shadow_offset(id).map_or(0, |(dx, dy)| {
            dx.unsigned_abs().max(dy.unsigned_abs()) + depth.soft
        });
        let over = self.get(id).map_or(0, |n| n.kind.overhang());
        depth.reach().max(fallen).saturating_add(over)
    }

    /// Where `rect`, a part of the screen `id` changed in as it stands,
    /// shows once `id` is turned, having sized its picture and marked that
    /// much of it to be drawn again.
    pub(super) fn turned(&mut self, id: NodeId, rect: Rect) -> Rect {
        let turn = self.turn(id);
        let (false, Some(now)) = (turn.is_none(), self.absolute_rect(id)) else {
            return rect;
        };
        let pad = self.turn_pad(id);
        let slots = self.turns.pictures.get_mut();
        let at = match slots.iter().position(|s| s.node == id) {
            Some(at) => at,
            None if slots.try_reserve(1).is_err() => return rect,
            None => {
                slots.push(Slot {
                    node: id,
                    at: now,
                    pad: u32::MAX,
                    pixels: Vec::new(),
                    stale: None,
                });
                slots.len() - 1
            }
        };
        let slot = &mut slots[at];
        let mut before = None;
        if (slot.at, slot.pad) != (now, pad) {
            if slot.pad != u32::MAX && !slot.pixels.is_empty() {
                before = Some(Spin::of(slot.at, turn.degrees).bounds(slot.reach()));
            }
            let moved_only = slot.at.size == now.size && slot.pad == pad;
            (slot.at, slot.pad) = (now, pad);
            if !moved_only {
                let size = slot.size();
                let need = (size.w as usize).saturating_mul(size.h as usize);
                slot.pixels = Vec::new();
                if need <= MAX_TURN_PIXELS && slot.pixels.try_reserve_exact(need).is_ok() {
                    slot.pixels.resize(need, [0; 4]);
                }
                slot.stale = Some(Rect::new(0, 0, size.w, size.h));
            }
        }
        if slot.pixels.is_empty() {
            return rect;
        }
        let all = slot.reach();
        let part = if all.contains_rect(rect) { rect } else { all };
        slot.spoil(part);
        let shown = Spin::of(now, turn.degrees).bounds(part);
        if let Some(before) = before {
            self.dirty.add(before);
        }
        shown
    }

    /// Where `rect`, a part of the screen something inside `group` changed
    /// in, shows: turned with the group when it turns its contents, having
    /// marked that much of the group's picture to be drawn again.
    pub(super) fn turned_within(&self, group: NodeId, rect: Rect) -> Rect {
        let turn = self.turn(group);
        let (false, true, Some(now)) = (turn.is_none(), turn.contents, self.absolute_rect(group))
        else {
            return rect;
        };
        let Ok(mut slots) = self.turns.pictures.try_borrow_mut() else {
            return rect;
        };
        let Some(slot) = slots.iter_mut().find(|s| s.node == group) else {
            return rect;
        };
        if slot.pixels.is_empty() {
            return rect;
        }
        // Whatever holds the group may have moved it without its knowing.
        slot.at = Rect {
            origin: now.origin,
            ..slot.at
        };
        // Nothing inside is drawn past the picture, so a change out there
        // shows nowhere.
        let Some(part) = rect.intersection(slot.reach()) else {
            return Rect::new(rect.left(), rect.top(), 0, 0);
        };
        slot.spoil(part);
        Spin::of(slot.at, turn.degrees).bounds(part)
    }

    /// Take the picture `id` is turned from, to draw into and turn onto the
    /// screen. `None` when it has none, and is drawn as it stands.
    pub(crate) fn take_picture(&self, id: NodeId) -> Option<Taken> {
        let mut slots = self.turns.pictures.try_borrow_mut().ok()?;
        let slot = slots.iter_mut().find(|s| s.node == id)?;
        if slot.pixels.is_empty() {
            return None;
        }
        Some(Taken {
            pixels: core::mem::take(&mut slot.pixels),
            size: slot.size(),
            pad: slot.pad,
            stale: slot.stale.take(),
        })
    }

    /// Give back the picture [taken](Self::take_picture) for `id`.
    pub(crate) fn put_picture(&self, id: NodeId, pixels: Vec<Pixel>) {
        let Ok(mut slots) = self.turns.pictures.try_borrow_mut() else {
            return;
        };
        if let Some(slot) = slots.iter_mut().find(|s| s.node == id) {
            slot.pixels = pixels;
        }
    }

    /// How many bytes are held for the picture `id` is turned from: none
    /// for a widget that does not turn, or is too large to.
    #[must_use]
    pub fn turn_bytes(&self, id: NodeId) -> usize {
        let slots = self.turns.pictures.try_borrow();
        slots.map_or(0, |s| {
            let own = s.iter().filter(|s| s.node == id);
            own.map(|s| s.pixels.len() * size_of::<Pixel>()).sum()
        })
    }

    /// How many bytes the tree holds for the pictures of turned widgets,
    /// all of it taken as they were told to turn and none while drawing.
    #[must_use]
    pub fn turn_memory(&self) -> usize {
        let slots = self.turns.pictures.try_borrow();
        slots.map_or(0, |s| {
            s.iter().map(|s| s.pixels.len() * size_of::<Pixel>()).sum()
        })
    }
}

#[cfg(test)]
mod tests;
