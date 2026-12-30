// SPDX-License-Identifier: GPL-3.0-only
//! The retained widget tree.
//!
//! A scene is built once and persists; mutating a widget through a [`Node`]
//! accessor records that it changed, and the compositor repaints only what
//! those changes touched. The tree is a flat `Vec<Node>` with `u32` indices
//! rather than trait objects, so it sits in one block, a node id is a number a
//! scene file can name, and a fixed-pool heap does not fragment. The cost is
//! that [`Kind`] is a closed enum, which an embedded UI can afford.

use alloc::string::String;
use alloc::vec::Vec;

use crate::input::Axis;
use crate::render::Damage;
use crate::{Color, Point, Rect};

mod fade;
mod feedback;
mod hit;
pub mod hold;
mod kind;
pub(crate) mod lean;
pub(crate) mod reflect;
pub mod shadow;
pub mod turn;
pub use hit::{hit_test, reflection_at};
pub use kind::symbol::Symbol;
pub use kind::{
    Accent, Align, BindTarget, Kind, Lights, MAX_READING_RECTS, MAX_SEGMENTS, NeedleShape, Newest,
    TrackShape, VAlign, Zone, lit_segments, mark_reach, unlit,
};
pub use kind::{bank, drawn, mech, outline, pointer, readout, reflection, ruler, sweep, symbol};
pub use reflect::MAX_REFLECTION_PIXELS;

/// Index of a node within a [`Tree`]: a plain number, so a widget can hold
/// its children without borrowing the tree.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct NodeId(pub u32);

/// The root of every tree, created by [`Tree::new`].
pub const ROOT: NodeId = NodeId(0);

/// How deep a recursive walk of the tree goes before it gives up, which is as
/// deep as the scene builder nests.
const MAX_DEPTH: u32 = 64;

/// One widget.
#[derive(Clone, Debug)]
pub struct Node {
    /// Position and size, in the coordinate space of the parent.
    pub rect: Rect,
    /// What this widget draws.
    pub kind: Kind,
    /// Whether this widget and its children are drawn at all.
    pub visible: bool,
    /// Whether edges are blended by coverage, or `None` to draw the way the
    /// parent does. The document root takes the scene's own setting.
    pub antialias: Option<bool>,
    /// Degrees the widget leans, its top to the right when positive, within
    /// its box. Its children stand as they are.
    pub lean: i8,
    /// Optional name from the scene file, for the application to look up by.
    pub name: Option<String>,
    /// Children, drawn in order, so later siblings paint over earlier ones.
    pub children: Vec<NodeId>,
    /// Parent, or `None` for the root.
    pub parent: Option<NodeId>,
}

/// A whole widget tree, stored as one contiguous arena.
#[derive(Clone, Debug)]
pub struct Tree {
    nodes: Vec<Node>,
    dirty: Damage,
    feedback: feedback::Feedback,
    fades: fade::Fades,
    lighting: shadow::Lighting,
    holds: hold::Holds,
    turns: turn::Turns,
    reflections: reflect::Reflections,
}

impl Tree {
    /// A new tree whose root fills `bounds`.
    #[must_use]
    pub fn new(bounds: Rect) -> Self {
        let root = Node {
            rect: bounds,
            kind: Kind::Panel {
                background: Color::TRANSPARENT,
            },
            visible: true,
            antialias: None,
            lean: 0,
            name: None,
            children: Vec::new(),
            parent: None,
        };
        let mut dirty = Damage::new();
        // The first frame has to paint everything; there is no previous frame
        // for anything to be unchanged relative to.
        dirty.add(bounds);
        Self {
            nodes: alloc::vec![root],
            dirty,
            feedback: feedback::Feedback::default(),
            fades: fade::Fades::default(),
            lighting: shadow::Lighting::default(),
            holds: hold::Holds::default(),
            turns: turn::Turns::default(),
            reflections: reflect::Reflections::default(),
        }
    }

    /// Number of nodes, including the root.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree holds only its root.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }

    /// Borrow a node.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0 as usize)
    }

    /// Add `node` as the last child of `parent`, marking it dirty. `None` if
    /// `parent` does not exist.
    pub fn push(&mut self, parent: NodeId, mut node: Node) -> Option<NodeId> {
        self.nodes.get(parent.0 as usize)?;
        let id = NodeId(u32::try_from(self.nodes.len()).ok()?);
        node.parent = Some(parent);
        // The tree owns parentage, so any children the caller put on the node
        // are ids it invented: children arrive by being pushed.
        node.children.clear();
        self.nodes.push(node);
        self.nodes[parent.0 as usize].children.push(id);
        self.touch(id);
        Some(id)
    }

    /// Move a node, marking both the old and new positions dirty, because
    /// the pixels it vacated still show it.
    pub fn set_rect(&mut self, id: NodeId, rect: Rect) -> Option<()> {
        let old = self.nodes.get(id.0 as usize)?.rect;
        if old == rect {
            return Some(());
        }
        let parent = self.nodes[id.0 as usize].parent;
        self.nodes[id.0 as usize].rect = rect; // First: marking sizes the picture of its haze.
        let over = -(self.nodes[id.0 as usize].kind.overhang() as i32);
        self.mark(id, self.absolute_of_opt(parent, old).inset(over));
        self.mark(id, self.absolute_of_opt(parent, rect).inset(over));
        Some(())
    }

    /// Replace what a node draws, marking it dirty.
    pub fn set_kind(&mut self, id: NodeId, kind: Kind) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        let absolute = self.absolute_of_opt(node.parent, node.rect);
        let over = node.kind.overhang().max(kind.overhang());
        self.nodes[id.0 as usize].kind = kind;
        self.mark(id, absolute.inset(-(over as i32)));
        self.spoil_reflection(id);
        Some(())
    }

    /// Show or hide a node and its subtree.
    pub fn set_visible(&mut self, id: NodeId, visible: bool) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        if node.visible == visible {
            return Some(());
        }
        self.nodes[id.0 as usize].visible = visible;
        // Dirty either way: appearing needs painting, and disappearing needs
        // whatever was underneath painting back.
        self.touch(id)
    }

    /// Set the fraction a gauge widget shows, marking what moved dirty.
    ///
    /// `None` if the node does not exist or has no reading. A value equal to
    /// the current one marks nothing, so a steady reading costs no repaint.
    pub fn set_reading(&mut self, id: NodeId, value: f32) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        // A chart keeping a window is a reading over *time*: an empty one has
        // no previous reading yet still takes its first sample, and the same
        // value twice is two samples, because a gauge sitting still is when
        // a trace has to keep drawing a flat line.
        let tracking = node.kind.tracks();
        let old = match node.kind.reading() {
            Some(v) => v,
            None if tracking => value,
            None => return None,
        };
        if old == value && !tracking {
            return Some(());
        }
        // Not the whole rectangle: a dial's arc and needle each own the
        // entire face while changing only the wedge between two readings.
        let absolute = self.standing(node);
        let mut rects = [Rect::ZERO; MAX_READING_RECTS];
        let n = node.kind.reading_damage(absolute, old, value, &mut rects);
        // In place, so a reading that arrives every frame allocates nothing.
        if !self.nodes[id.0 as usize].kind.put_reading(value) {
            return None;
        }
        self.mark_each(id, &rects[..n]);
        Some(())
    }

    /// Turn a [`Kind::Pager`] to `page`, showing that child and hiding the rest.
    ///
    /// Returns the page landed on. `None` if the node is not a pager or
    /// `page` is past its last child: refused rather than clamped, because a
    /// pager showing nothing is a blank screen. Pages are shown and hidden
    /// through [`Self::set_visible`], so the pager wins over anything else
    /// the scene bound to a page's `visible`.
    pub fn set_page(&mut self, id: NodeId, page: u32) -> Option<u32> {
        let node = self.nodes.get_mut(id.0 as usize)?;
        let pages = node.children.len();
        let Kind::Pager { page: showing, .. } = &mut node.kind else {
            return None;
        };
        if page as usize >= pages {
            return None;
        }
        *showing = page;
        for i in 0..pages {
            let child = self.nodes[id.0 as usize].children[i];
            self.set_visible(child, i == page as usize);
        }
        Some(page)
    }

    /// Turn a pager one page along, `forwards` or back.
    ///
    /// Returns the page landed on, or `None` if there is nowhere to go, which
    /// lets a swipe fall through to an enclosing pager.
    pub fn step_page(&mut self, id: NodeId, forwards: bool) -> Option<u32> {
        let node = self.nodes.get(id.0 as usize)?;
        let Kind::Pager { page, wrap, .. } = node.kind else {
            return None;
        };
        let pages = u32::try_from(node.children.len()).ok()?;
        if pages == 0 {
            return None;
        }
        let next = match (forwards, wrap) {
            (true, _) if page < pages - 1 => page + 1,
            (true, true) => 0,
            (false, _) if page > 0 => page - 1,
            (false, true) => pages - 1,
            _ => return None,
        };
        self.set_page(id, next)
    }

    /// The page a pager's child is, by the `name` its scene file gave it.
    #[must_use]
    pub fn page_named(&self, pager: NodeId, name: &str) -> Option<u32> {
        let node = self.get(pager)?;
        node.kind.page()?;
        node.children
            .iter()
            .position(|c| {
                self.get(*c)
                    .and_then(|n| n.name.as_deref())
                    .is_some_and(|n| n == name)
            })
            .and_then(|i| u32::try_from(i).ok())
    }

    /// The nearest pager at or above `id`, walking towards the root.
    #[must_use]
    pub fn enclosing_pager(&self, id: NodeId) -> Option<NodeId> {
        let mut cursor = Some(id);
        // Bounded by the node count for the same reason `absolute_of` is: a
        // corrupt tree must not hang the display.
        for _ in 0..=self.nodes.len() {
            let here = cursor?;
            let node = self.get(here)?;
            if node.kind.page().is_some() {
                return Some(here);
            }
            cursor = node.parent;
        }
        None
    }

    /// The innermost visible pager whose rectangle covers `point` and whose
    /// `axis` answers `axis`, or `None` if a swipe there turns nothing.
    ///
    /// Not a hit test: a swipe starting on bare canvas between two widgets
    /// still has to turn the page it started over.
    #[must_use]
    pub fn pager_at(&self, point: Point, axis: Axis) -> Option<NodeId> {
        self.pager_at_inner(ROOT, point, axis, 0)
    }

    fn pager_at_inner(&self, id: NodeId, point: Point, axis: Axis, depth: u32) -> Option<NodeId> {
        if depth > MAX_DEPTH {
            return None;
        }
        let node = self.get(id)?;
        if !node.visible {
            return None;
        }
        if id != ROOT && !self.absolute_rect(id)?.contains(point) {
            return None;
        }
        // Innermost wins, and later siblings are on top, so the search runs
        // in reverse paint order exactly as the hit test does.
        for &child in node.children.iter().rev() {
            if let Some(found) = self.pager_at_inner(child, point, axis, depth + 1) {
                return Some(found);
            }
        }
        match node.kind {
            Kind::Pager { axis: a, swipe, .. }
                if swipe && a == axis && !node.children.is_empty() =>
            {
                Some(id)
            }
            _ => None,
        }
    }

    /// Set how tall a segbar's lit cells stand, marking it dirty if changed.
    ///
    /// `None` if the node does not exist or has no second axis.
    pub fn set_height(&mut self, id: NodeId, value: f32) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        let old = node.kind.height()?;
        if old == value {
            return Some(());
        }
        // Only the rows the lit cells gain or lose, which for a change too
        // small to move a dash is nothing at all.
        let absolute = self.standing(node);
        let mut rects = [Rect::ZERO; MAX_READING_RECTS];
        let n = node.kind.height_damage(absolute, old, value, &mut rects);
        self.nodes[id.0 as usize].kind.put_height(value);
        self.mark_each(id, &rects[..n]);
        Some(())
    }

    /// Set the text a label or readout shows, marking it dirty if it changed.
    ///
    /// `None` if the node does not exist or shows no text.
    pub fn set_text(&mut self, id: NodeId, text: &str) -> Option<()> {
        let node = self.nodes.get(id.0 as usize)?;
        let old = node.kind.text()?;
        if old == text {
            return Some(());
        }
        // Only the digits that changed, where the kind can say which.
        let absolute = self.standing(node);
        let mut rects = [Rect::ZERO; MAX_READING_RECTS];
        let n = node.kind.text_damage(absolute, old, text, &mut rects);
        self.nodes[id.0 as usize].kind.put_text(text);
        self.mark_each(id, &rects[..n]);
        Some(())
    }

    /// Start or stop a [`Kind::Anim`] widget. `None` if the node does not
    /// exist or is not an animation.
    pub fn set_playing(&mut self, id: NodeId, playing: bool) -> Option<()> {
        let Kind::Anim { playing: p, .. } = &mut self.nodes.get_mut(id.0 as usize)?.kind else {
            return None;
        };
        *p = playing;
        self.touch(id)
    }

    /// Jump a [`Kind::Anim`] widget to a frame, resetting the time
    /// accumulated towards the next so the seek lands on the frame.
    pub fn seek(&mut self, id: NodeId, frame: u32) -> Option<()> {
        let Kind::Anim {
            frame: f,
            elapsed_us,
            ..
        } = &mut self.nodes.get_mut(id.0 as usize)?.kind
        else {
            return None;
        };
        *f = frame;
        *elapsed_us = 0;
        self.touch(id)
    }

    /// Set a [`Kind::Anim`] widget's playback rate.
    pub fn set_speed(&mut self, id: NodeId, speed: f32) -> Option<()> {
        let Kind::Anim { speed: s, .. } = &mut self.nodes.get_mut(id.0 as usize)?.kind else {
            return None;
        };
        *s = speed;
        self.touch(id)
    }

    /// The position of `id` among its parent's children.
    #[must_use]
    pub fn index_in_parent(&self, id: NodeId) -> Option<usize> {
        let parent = self.get(id)?.parent?;
        self.get(parent)?.children.iter().position(|c| *c == id)
    }

    /// The chain of `children` indices from the document's root node down to
    /// `id`, which is the route an editor takes through the source text.
    ///
    /// `None` for [`ROOT`] itself, which is no node in the document: the
    /// document's root is ROOT's only child.
    #[must_use]
    pub fn document_path(&self, id: NodeId) -> Option<Vec<usize>> {
        if id == ROOT {
            return None;
        }
        let mut out = Vec::new();
        let mut cursor = id;
        // Bounded by the node count: parents strictly precede their children,
        // so this terminates, but a corrupt tree must not hang an editor.
        for _ in 0..self.nodes.len() {
            out.push(self.index_in_parent(cursor)?);
            let parent = self.get(cursor)?.parent?;
            if parent == ROOT {
                out.reverse();
                // The first hop is ROOT -> the document's root node, which the
                // format spells "root" rather than children[0].
                out.remove(0);
                return Some(out);
            }
            cursor = parent;
        }
        None
    }

    /// Find a node by the `name` its scene file gave it.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .position(|n| n.name.as_deref() == Some(name))
            .and_then(|i| u32::try_from(i).ok())
            .map(NodeId)
    }

    /// What needs repainting.
    #[must_use]
    pub fn damage(&self) -> &Damage {
        &self.dirty
    }

    /// Forget the current damage, after a frame has been presented.
    pub fn clear_damage(&mut self) {
        self.dirty.clear();
    }

    /// A node's rectangle in screen coordinates, recomputed by walking to the
    /// root so that a move never has to touch every descendant.
    #[must_use]
    pub fn absolute_rect(&self, id: NodeId) -> Option<Rect> {
        let node = self.get(id)?;
        Some(self.absolute_of_opt(node.parent, node.rect))
    }

    fn absolute_of_opt(&self, parent: Option<NodeId>, rect: Rect) -> Rect {
        match parent {
            Some(p) => self.absolute_of(p, rect),
            None => rect,
        }
    }

    fn absolute_of(&self, parent: NodeId, rect: Rect) -> Rect {
        let mut out = rect;
        let mut cursor = Some(parent);
        // Bounded by the node count: `push` only ever sets a parent that
        // already exists, so the chain cannot contain a cycle, but a corrupt
        // tree must not hang the renderer either.
        for _ in 0..self.nodes.len() {
            let Some(id) = cursor else { break };
            let Some(n) = self.nodes.get(id.0 as usize) else {
                break;
            };
            out = out.translate(n.rect.left(), n.rect.top());
            cursor = n.parent;
        }
        out
    }
}

#[cfg(test)]
mod tests;
