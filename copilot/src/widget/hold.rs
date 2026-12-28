// SPDX-License-Identifier: GPL-3.0-only
//! What a widget does to the widgets inside it: cut them to its outline,
//! or lean them with it.
//!
//! Kept beside the tree, as a shadow is: most widgets do neither.

use alloc::vec::Vec;

use crate::Rect;

use super::{NodeId, Tree};

/// How a widget treats its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    /// Whether the children are drawn only inside the widget's outline: its
    /// points, its rounded box, or its box.
    pub clip: bool,
    /// Whether the widget's lean leans everything inside it as one picture,
    /// in which case nothing inside is drawn past the widget's box.
    pub lean: bool,
}

/// Every widget that holds its children some way, in node order.
#[derive(Clone, Debug, Default)]
pub(super) struct Holds(Vec<(NodeId, Hold)>);

impl Tree {
    /// How `id` treats its children.
    #[must_use]
    pub fn hold(&self, id: NodeId) -> Hold {
        let all = &self.holds.0;
        all.binary_search_by_key(&id, |(node, _)| *node)
            .map_or(Hold::default(), |at| all[at].1)
    }

    /// Have `id` treat its children as `hold` says, marking it dirty if
    /// that is a change.
    pub fn set_hold(&mut self, id: NodeId, hold: Hold) -> Option<()> {
        self.get(id)?;
        if self.hold(id) == hold {
            return Some(());
        }
        let all = &mut self.holds.0;
        match all.binary_search_by_key(&id, |(node, _)| *node) {
            Ok(at) if hold == Hold::default() => {
                all.remove(at);
            }
            Ok(at) => all[at].1 = hold,
            Err(at) => all.insert(at, (id, hold)),
        }
        self.touch(id)
    }

    /// `rect`, a part of node `id` that changed, widened to all of any
    /// leaning group it is in.
    ///
    /// A group leans as one picture, and where two of its pieces meet on a
    /// slanted row depends on what else of the row is drawn, so it is only
    /// ever repainted whole.
    pub(super) fn held(&self, id: NodeId, rect: Rect) -> Rect {
        if self.holds.0.is_empty() && !self.turns_any() {
            return rect;
        }
        let mut out = rect;
        let mut cursor = self.get(id).and_then(|n| n.parent);
        // Bounded by the node count, as every walk towards the root is.
        for _ in 0..self.nodes.len() {
            let Some(above) = cursor else { break };
            let Some(node) = self.get(above) else { break };
            if node.lean != 0
                && self.hold(above).lean
                && let Some(all) = self.absolute_rect(above)
            {
                out = out.union(all);
            }
            out = self.turned_within(above, out);
            cursor = node.parent;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;
    use crate::widget::{Kind, Node, ROOT};

    fn panel(rect: Rect, lean: i8) -> Node {
        Node {
            rect,
            kind: Kind::Panel {
                background: Color::BLACK,
            },
            visible: true,
            antialias: None,
            lean,
            name: None,
            children: Vec::new(),
            parent: None,
        }
    }

    #[test]
    fn a_widget_holds_nothing_until_told_to_and_forgets_when_told_not_to() {
        let mut t = Tree::new(Rect::new(0, 0, 100, 100));
        let id = t.push(ROOT, panel(Rect::new(10, 10, 50, 50), 0)).unwrap();
        assert_eq!(t.hold(id), Hold::default());
        let clip = Hold {
            clip: true,
            lean: false,
        };
        t.clear_damage();
        t.set_hold(id, clip).unwrap();
        assert_eq!(t.hold(id), clip);
        assert!(t.damage().bounds().is_some(), "a change of hold repaints");
        t.set_hold(id, Hold::default()).unwrap();
        assert_eq!(t.hold(id), Hold::default());
        assert!(t.set_hold(NodeId(99), clip).is_none());
    }

    #[test]
    fn a_change_inside_a_leaning_group_repaints_the_whole_group() {
        let mut t = Tree::new(Rect::new(0, 0, 200, 200));
        let group = t.push(ROOT, panel(Rect::new(20, 30, 100, 80), 10)).unwrap();
        let inside = t.push(group, panel(Rect::new(5, 5, 10, 10), 0)).unwrap();
        let lean = Hold {
            clip: false,
            lean: true,
        };
        t.set_hold(group, lean).unwrap();
        t.clear_damage();
        t.touch(inside).unwrap();
        assert_eq!(t.damage().bounds(), Some(Rect::new(20, 30, 100, 80)));

        // A group told to lean its contents but standing upright leans
        // nothing, so a change inside it is only that change.
        let mut t = Tree::new(Rect::new(0, 0, 200, 200));
        let group = t.push(ROOT, panel(Rect::new(20, 30, 100, 80), 0)).unwrap();
        let inside = t.push(group, panel(Rect::new(5, 5, 10, 10), 0)).unwrap();
        t.set_hold(group, lean).unwrap();
        t.clear_damage();
        t.touch(inside).unwrap();
        assert_eq!(t.damage().bounds(), Some(Rect::new(25, 35, 10, 10)));
    }
}
