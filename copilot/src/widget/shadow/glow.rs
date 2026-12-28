// SPDX-License-Identifier: GPL-3.0-only
//! The pictures a haze and a soft shadow are blended from, kept beside the
//! tree.
//!
//! Each is a widget's light, blurred, at a fraction of its size. The memory
//! is taken when a widget gains the effect or changes size and never while a
//! frame draws, which is why it lives here and not in the renderer; it sits
//! behind a `RefCell` because composing borrows the tree shared and still
//! has to fill a picture the first time it is wanted.

use alloc::vec::Vec;
use core::cell::{RefCell, RefMut};

use crate::{Rect, Size};

use super::super::{Kind, NodeId, Tree};
use super::Depth;

/// The most cells one picture has: two megabytes of working store and a
/// megabyte kept. A widget too large for that at its spread is drawn
/// coarser, not left without.
pub const MAX_GLOW_CELLS: usize = 1 << 18;

/// The most cells kept between frames for all widgets together, at four
/// bytes each. A widget past it shares one picture with the others past it,
/// and is blurred again whenever it is painted after another of them.
pub const GLOW_CACHE_CELLS: usize = 1 << 21;

/// The most pixels across one cell may cover. A widget needing more, which
/// is one some hundred thousand pixels across, has no picture and no haze.
const MAX_SCALE: u32 = 1 << 10;

/// One cell while it is being worked on: red, green, blue and alpha, each
/// multiplied by the alpha.
pub(crate) type Work = [u16; 4];

/// One cell as it is kept: the same four, out of 255.
pub(crate) type Cell = [u8; 4];

/// A block of a picture's cells: its first and last column, then its first
/// and last row.
pub(crate) type Span = [u32; 4];

/// The most blocks of one picture held to be redrawn before they are taken
/// as one: as many as a moving reading marks at once.
const MAX_STALE: usize = super::super::MAX_READING_RECTS;

/// The parts of a picture its widget has changed under since it was drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stale {
    spans: [Span; MAX_STALE],
    len: usize,
}

impl Stale {
    /// Add `span`, or with no room left fold them all into the one block
    /// that holds every one.
    fn add(&mut self, span: Span) {
        if let Some(slot) = self.spans.get_mut(self.len) {
            *slot = span;
            self.len += 1;
            return;
        }
        let around = |a: Span, b: Span| {
            [
                a[0].min(b[0]),
                a[1].max(b[1]),
                a[2].min(b[2]),
                a[3].max(b[3]),
            ]
        };
        self.spans[0] = self.spans.iter().copied().fold(span, around);
        self.len = 1;
    }

    /// The blocks to redraw.
    pub(crate) fn spans(&self) -> &[Span] {
        &self.spans[..self.len]
    }

    /// Forget them, the picture having been redrawn.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }
}

/// Which of a widget's two pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    /// The light off its lit parts.
    Haze,
    /// Its shadow, when that has a soft edge.
    Shadow,
}

/// How a picture is laid out over the widget it is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    /// How many pixels across one cell covers.
    pub scale: u32,
    /// How far the blur carries light, in cells.
    pub reach: u32,
    /// How many cells lie outside the widget's box on every side.
    pub pad: u32,
    /// The picture's width, in cells.
    pub w: u32,
    /// The picture's height, in cells.
    pub h: u32,
}

impl Layout {
    /// The layout for a widget of `size` whose effect spreads `spread`
    /// pixels, or `None` when there is nothing to spread or far too much.
    pub(crate) fn of(size: Size, spread: u32) -> Option<Self> {
        if size.w == 0 || size.h == 0 || spread == 0 {
            return None;
        }
        // A quarter of the spread leaves the blur three cells to work over,
        // which is enough that no cell shows.
        let mut scale = (spread / 4).max(1);
        loop {
            // Stretching the picture back carries light half a cell further,
            // and the box's outer cells overhang it by up to half of another.
            let reach = if scale == 1 {
                spread
            } else {
                (spread / scale).saturating_sub(1)
            };
            let pad = spread.div_ceil(scale).max(reach + u32::from(scale > 1));
            let w = u64::from(size.w.div_ceil(scale)) + 2 * u64::from(pad);
            let h = u64::from(size.h.div_ceil(scale)) + 2 * u64::from(pad);
            if w.saturating_mul(h) <= MAX_GLOW_CELLS as u64 {
                return Some(Self {
                    scale,
                    reach,
                    pad,
                    w: w as u32,
                    h: h as u32,
                });
            }
            scale += (scale / 4).max(1);
            if scale > MAX_SCALE {
                return None;
            }
        }
    }

    /// Where in the picture, in pixels, the corner of a widget of `size`
    /// lies: past the padding, and centred in the cells its box rounds up to.
    pub(crate) fn inset(self, size: Size) -> (i32, i32) {
        let along = |cells: u32, len: u32| {
            let own = u64::from(cells.saturating_sub(2 * self.pad)) * u64::from(self.scale);
            let slack = own.saturating_sub(u64::from(len)) / 2;
            (u64::from(self.pad) * u64::from(self.scale) + slack).min(i32::MAX as u64) as i32
        };
        (along(self.w, size.w), along(self.h, size.h))
    }

    /// How many cells the picture has.
    pub(crate) fn cells(self) -> usize {
        self.w as usize * self.h as usize
    }

    /// The cells under `changed`, which is measured in pixels from the
    /// corner of a widget of `size`, or `None` when it misses the picture.
    pub(crate) fn under(self, size: Size, changed: Rect) -> Option<Span> {
        let (dx, dy) = self.inset(size);
        let along = |from: i32, len: u32, inset: i32, cells: u32| {
            let first = i64::from(from) + i64::from(inset);
            let last = first + i64::from(len) - 1;
            let scale = i64::from(self.scale);
            let first = first.div_euclid(scale).max(0);
            let last = last.div_euclid(scale).min(i64::from(cells) - 1);
            (first <= last).then_some((first as u32, last as u32))
        };
        let (x0, x1) = along(changed.left(), changed.size.w, dx, self.w)?;
        let (y0, y1) = along(changed.top(), changed.size.h, dy, self.h)?;
        Some([x0, x1, y0, y1])
    }

    /// `span` with `by` more cells on every side, as far as the picture
    /// goes.
    pub(crate) fn around(self, span: Span, by: u32) -> Span {
        let [x0, x1, y0, y1] = span;
        [
            x0.saturating_sub(by),
            x1.saturating_add(by).min(self.w.saturating_sub(1)),
            y0.saturating_sub(by),
            y1.saturating_add(by).min(self.h.saturating_sub(1)),
        ]
    }
}

/// One widget's picture.
#[derive(Clone, Debug)]
struct Slot {
    node: NodeId,
    effect: Effect,
    /// How many cells its layout has.
    need: usize,
    /// The layout and the size of widget the picture was last fitted to.
    laid: Option<(Layout, Size)>,
    /// Its own picture, or empty when it shares the spill.
    cells: Vec<Cell>,
    /// The antialiasing the picture was drawn with, or `None` when none of
    /// it can be kept.
    fresh: Option<bool>,
    /// What of a picture otherwise kept is to be drawn again.
    stale: Stale,
}

/// What a change to a widget does to its picture.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    /// Nothing of it can be kept.
    Whole,
    /// Only these pixels of the widget changed, measured from its corner.
    Within(Rect),
}

/// A picture opened for drawing or blending.
pub(crate) struct Picture<'a> {
    /// Working store, as large as the picture.
    pub work: &'a mut [Work],
    /// The picture itself.
    pub cells: &'a mut [Cell],
    /// The antialiasing it holds the widget drawn with, if it holds it.
    pub fresh: &'a mut Option<bool>,
    /// The parts of it to draw again even so.
    pub stale: &'a mut Stale,
}

/// Every picture a tree keeps, and the store they are worked out in.
#[derive(Clone, Debug, Default)]
pub(crate) struct Store {
    slots: Vec<Slot>,
    work: Vec<Work>,
    /// The one picture shared by every slot without its own.
    spill: Vec<Cell>,
    /// Which slot the spill holds.
    spilled: Option<usize>,
    /// Cells held by slots of their own.
    kept: usize,
}

/// Lengthen `v` to `len`, returning whether there was the memory to.
fn grow<T: Clone + Default>(v: &mut Vec<T>, len: usize) -> bool {
    let more = len.saturating_sub(v.len());
    if v.try_reserve_exact(more).is_err() {
        return false;
    }
    v.resize(v.len() + more, T::default());
    true
}

impl Store {
    fn find(&self, node: NodeId, effect: Effect) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.node == node && s.effect == effect)
    }

    /// Give `node`, a widget of `size`, a picture laid out as `layout` and
    /// stale by `change`, or take its picture away.
    fn fit(
        &mut self,
        node: NodeId,
        effect: Effect,
        layout: Option<Layout>,
        size: Size,
        change: Change,
    ) {
        let found = self.find(node, effect);
        let Some(layout) = layout else {
            if let Some(at) = found {
                self.kept -= self.slots[at].cells.len();
                self.slots.swap_remove(at);
                self.spilled = None;
            }
            return;
        };
        let need = layout.cells();
        let at = match found {
            Some(at) => at,
            None if self.slots.try_reserve(1).is_err() => return,
            None => {
                self.slots.push(Slot {
                    node,
                    effect,
                    need: 0,
                    laid: None,
                    cells: Vec::new(),
                    fresh: None,
                    stale: Stale::default(),
                });
                self.slots.len() - 1
            }
        };
        // Short of memory the picture cannot be opened, and the widget goes
        // without its haze rather than the frame without its widget.
        grow(&mut self.work, need);
        let slot = &mut self.slots[at];
        let laid = Some((layout, size));
        match change {
            // A picture laid out as it was holds everything else as it is.
            Change::Within(changed) if slot.laid == laid => {
                if let Some(span) = layout.under(size, changed) {
                    slot.stale.add(span);
                }
            }
            _ => slot.fresh = None,
        }
        slot.laid = laid;
        if slot.need == need {
            return;
        }
        self.kept -= slot.cells.len();
        slot.cells = Vec::new();
        slot.need = need;
        self.spilled = None;
        if self.kept + need <= GLOW_CACHE_CELLS && grow(&mut slot.cells, need) {
            self.kept += need;
        } else {
            grow(&mut self.spill, need);
        }
    }

    /// Open the picture of `node` laid out in `need` cells, or `None` when
    /// it has none that size.
    pub(crate) fn open(
        &mut self,
        node: NodeId,
        effect: Effect,
        need: usize,
    ) -> Option<Picture<'_>> {
        let at = self.find(node, effect)?;
        let slot = &mut self.slots[at];
        if slot.need != need {
            return None;
        }
        let cells = if slot.cells.is_empty() {
            if self.spilled != Some(at) {
                slot.fresh = None;
                self.spilled = Some(at);
            }
            self.spill.get_mut(..need)?
        } else {
            &mut slot.cells[..]
        };
        Some(Picture {
            work: self.work.get_mut(..need)?,
            cells,
            fresh: &mut slot.fresh,
            stale: &mut slot.stale,
        })
    }

    /// Bytes held: the working store, the spill and every kept picture.
    fn bytes(&self) -> usize {
        self.work.len() * size_of::<Work>() + (self.spill.len() + self.kept) * size_of::<Cell>()
    }
}

/// A tree's pictures, borrowed for the length of one widget's haze.
#[derive(Clone, Debug, Default)]
pub(super) struct Glows(RefCell<Store>);

/// Whether `kind` is a plain rectangle, whose haze is worked out exactly and
/// needs no picture.
pub(crate) fn is_plain(kind: &Kind) -> bool {
    match kind {
        Kind::Led {
            symbol: None,
            print,
            ..
        } => print.is_plain(),
        Kind::Panel { .. } => true,
        _ => false,
    }
}

impl Tree {
    /// Size the pictures `id` needs for the effects in `depth`, and mark
    /// them stale where `marked` covers the widget: called with every
    /// change to it.
    pub(super) fn refit(&mut self, id: NodeId, depth: Depth, marked: Rect) {
        let Some(node) = self.get(id) else { return };
        let size = node.rect.size;
        // A change that takes in the whole box may be to anything about the
        // widget, its light included, and that reaches past the box.
        let corner = self
            .absolute_rect(id)
            .filter(|all| !marked.contains_rect(*all));
        let corner = corner.and_then(|all| all.left().checked_neg().zip(all.top().checked_neg()));
        let change = corner.map_or(Change::Whole, |(dx, dy)| {
            Change::Within(marked.translate(dx, dy))
        });
        let haze = (depth.glow_strength > 0 && !is_plain(&node.kind))
            .then(|| Layout::of(size, depth.glow))
            .flatten();
        let shadow = self.shadow(id).and_then(|_| Layout::of(size, depth.soft));
        let store = self.lighting.glows.0.get_mut();
        if store.slots.is_empty() && haze.is_none() && shadow.is_none() {
            return;
        }
        store.fit(id, Effect::Haze, haze, size, change);
        store.fit(id, Effect::Shadow, shadow, size, change);
    }

    /// The pictures, for the renderer to draw into and blend from. `None`
    /// while they are already borrowed.
    pub(crate) fn glows(&self) -> Option<RefMut<'_, Store>> {
        self.lighting.glows.0.try_borrow_mut().ok()
    }

    /// How many bytes the tree holds for hazes and soft shadows, all of it
    /// taken as widgets gained them and none of it while drawing.
    #[must_use]
    pub fn glow_memory(&self) -> usize {
        self.lighting.glows.0.try_borrow().map_or(0, |s| s.bytes())
    }
}

#[cfg(test)]
mod tests;
