// SPDX-License-Identifier: GPL-3.0-only
//! Small questions asked of one widget: what to call it, where it sits.

use copilot::widget::{Node, NodeId, Tree};

/// A widget's name and kind, the way the outliner shows it.
pub(crate) fn describe_node(node: &Node) -> String {
    let title = crate::starter::widget_title(crate::kind_name(&node.kind));
    // A label with no name is known by what it says: thirty rows reading
    // "Text" tell nobody which one is the odometer's unit.
    let said = match &node.kind {
        copilot::widget::Kind::Label { text, .. } if !text.trim().is_empty() => {
            Some(format!("\u{201c}{}\u{201d}", text.trim()))
        }
        _ => None,
    };
    match node.name.clone().or(said) {
        Some(n) => format!("{n}  ({title})"),
        None => title.to_string(),
    }
}

/// Whether `id` sits somewhere below `ancestor` in the tree.
pub(crate) fn is_inside(tree: &Tree, id: NodeId, ancestor: NodeId) -> bool {
    let mut cursor = tree.get(id).and_then(|n| n.parent);
    for _ in 0..tree.len() {
        // Bounded by the node count, so a corrupt tree cannot hang the editor.
        match cursor {
            Some(p) if p == ancestor => return true,
            Some(p) => cursor = tree.get(p).and_then(|n| n.parent),
            None => return false,
        }
    }
    false
}

/// A rect as the scene format writes it.
pub(crate) fn rect_text(r: copilot::Rect) -> String {
    format!("[{}, {}, {}, {}]", r.left(), r.top(), r.size.w, r.size.h)
}
