// SPDX-License-Identifier: GPL-3.0-only
//! What a bound widget shows when its reading goes away.
//!
//! A gauge nothing has written leaves its widget as the scene drew it, and a
//! reading that stops must look the same, or a dead bus is a dash frozen at
//! its last values. So what each bound widget was authored showing is kept
//! from when the scene is built, where allocating is allowed, and put back
//! the moment its binding has nothing to show.

use alloc::string::String;
use alloc::vec::Vec;

use crate::widget::{BindTarget, NodeId, Tree};

use super::Binding;

/// What one binding's widget was authored showing on the axis it drives.
#[derive(Clone, Debug, PartialEq)]
enum Authored {
    /// Nothing that can be put back: a chart's window, or a node that is gone.
    Nothing,
    /// A reading or a height.
    Fraction(f32),
    /// A label's, readout's or counter's text.
    Text(String),
    /// Visible, or lit.
    Flag(bool),
}

/// One binding's widget at rest, and whether a reading has moved it since.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rest {
    /// The binding this was taken for, so a list of bindings edited since is
    /// not handed another widget's state.
    node: NodeId,
    target: BindTarget,
    authored: Authored,
    live: bool,
}

impl Rest {
    /// What `binding`'s widget shows now, taken as how it was authored.
    fn of(tree: &Tree, binding: &Binding) -> Self {
        let node = tree.get(binding.node);
        let kind = node.map(|n| &n.kind);
        let fraction = |f: Option<f32>| f.map_or(Authored::Nothing, Authored::Fraction);
        let authored = match binding.target {
            BindTarget::Reading => fraction(kind.and_then(|k| k.reading())),
            BindTarget::Height => fraction(kind.and_then(|k| k.height())),
            BindTarget::Text => kind
                .and_then(|k| k.text())
                .map_or(Authored::Nothing, |t| Authored::Text(String::from(t))),
            BindTarget::Visible => node.map_or(Authored::Nothing, |n| Authored::Flag(n.visible)),
            BindTarget::Lit => tree
                .lit(binding.node)
                .map_or(Authored::Nothing, |lit| Authored::Flag(lit.on)),
        };
        Self {
            node: binding.node,
            target: binding.target,
            authored,
            live: false,
        }
    }

    /// Note whether `binding` had a reading this frame, and put its widget
    /// back as authored on the frame it stops having one.
    fn follow(&mut self, binding: &Binding, tree: &mut Tree, had: bool) {
        if (self.node, self.target) != (binding.node, binding.target) {
            return;
        }
        if had || !self.live {
            self.live = had;
            return;
        }
        self.live = false;
        let _ = match (&self.authored, self.target) {
            (Authored::Fraction(f), BindTarget::Height) => tree.set_height(self.node, *f),
            (Authored::Fraction(f), _) => tree.set_reading(self.node, *f),
            (Authored::Text(text), _) => tree.set_text(self.node, text),
            (Authored::Flag(on), BindTarget::Lit) => tree.set_lit(self.node, *on),
            (Authored::Flag(on), _) => tree.set_visible(self.node, *on),
            (Authored::Nothing, _) => None,
        };
    }
}

/// Every binding's widget as the tree has it now, in the bindings' order.
pub(crate) fn capture(tree: &Tree, bindings: &[Binding]) -> Vec<Rest> {
    bindings.iter().map(|b| Rest::of(tree, b)).collect()
}

/// Show every binding's reading on its widget, and put back as authored each
/// widget whose reading has gone. Returns how many had one.
pub(crate) fn apply(tree: &mut Tree, bindings: &[Binding], rests: &mut [Rest]) -> usize {
    let mut shown = 0;
    for (i, binding) in bindings.iter().enumerate() {
        let had = binding.apply(tree);
        shown += usize::from(had);
        if let Some(rest) = rests.get_mut(i) {
            rest.follow(binding, tree, had);
        }
    }
    shown
}
