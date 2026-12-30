// SPDX-License-Identifier: GPL-3.0-only
//! What need not be drawn, because something solid is drawn over all of it.
//!
//! A digit changing in a display's window repaints a few thousand pixels of
//! that window, and the plate, its ruling and the window's own light all lie
//! under them. Drawing those first costs more than the digit does.

use crate::Rect;
use crate::widget::{Kind, NodeId, Tree};

use super::damage::MAX_RECTS;

/// Whether `id`, standing at `at`, leaves nothing showing of what was drawn
/// before it anywhere in `clip`.
pub(super) fn hides(tree: &Tree, id: NodeId, at: Rect, clip: Rect) -> bool {
    let Some(node) = tree.get(id) else {
        return false;
    };
    let solid = match node.kind {
        Kind::Panel { background } => background.is_opaque() && at.contains_rect(clip),
        Kind::Gradient { from, to, .. } => {
            from.is_opaque() && to.is_opaque() && at.contains_rect(clip)
        }
        // Its corners are not filled, and an outline of its own may not be
        // filled anywhere.
        Kind::RoundRect {
            background,
            ref outline,
        } => {
            let within = at.inset(outline.radius.min(i32::MAX as u32) as i32);
            let plain = outline.points.is_empty() && outline.corners.is_empty();
            background.is_opaque() && plain && within.contains_rect(clip)
        }
        _ => false,
    };
    solid
        && node.visible
        && node.lean == 0
        && tree.opacity(id) == 255
        && tree.turn(id).is_none()
        && !tree.depth(id).glow_only
}

/// Call `draw` with each of `children`, in order, and those of `clips` that
/// no later one hides it in. Their parent stands at `at`.
pub(super) fn unhidden(
    tree: &Tree,
    children: &[NodeId],
    at: Rect,
    clips: &[Rect],
    mut draw: impl FnMut(NodeId, &[Rect]),
) {
    let mut first = [0; MAX_RECTS];
    // More than a repaint ever has are drawn whole.
    if clips.len() > first.len() {
        return children.iter().for_each(|child| draw(*child, clips));
    }
    for (first, clip) in first.iter_mut().zip(clips) {
        let hider = children.iter().rposition(|child| {
            tree.get(*child).is_some_and(|node| {
                let stands = node.rect.translate(at.left(), at.top());
                hides(tree, *child, stands, *clip)
            })
        });
        *first = hider.unwrap_or(0);
    }
    for (i, child) in children.iter().enumerate() {
        let mut shown = [Rect::ZERO; MAX_RECTS];
        let mut count = 0;
        for (clip, _) in clips.iter().zip(first).filter(|(_, first)| i >= *first) {
            shown[count] = *clip;
            count += 1;
        }
        if count > 0 {
            draw(*child, &shown[..count]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// The names drawn, in order, when `clips` of a scene holding a label
    /// called `under`, then `over`, are repainted.
    fn drawn(over: &str, clips: &[Rect]) -> Vec<(String, usize)> {
        let source = alloc::format!(
            r##"{{"width":100,"height":100,"root":{{"type":"panel","rect":[10,10,90,90],"children":[
               {{"type":"label","rect":[0,0,50,50],"name":"under","text":"x"}},
               {{"rect":[0,0,40,40],"name":"over",{over}}}]}}}}"##
        );
        let doc = crate::scene::parse(&source).expect("parses");
        let tree = crate::scene::build(&doc).expect("builds");
        let root = tree.get(NodeId(1)).expect("the root");
        let mut out = Vec::new();
        unhidden(&tree, &root.children, root.rect, clips, |id, clips| {
            let name = tree.get(id).and_then(|n| n.name.clone());
            out.push((name.unwrap_or_default(), clips.len()));
        });
        out
    }

    #[test]
    fn what_a_solid_widget_covers_is_left_out_and_nothing_else_is() {
        let inside = [Rect::new(20, 20, 10, 10)];
        let hidden = |over: &str, clips: &[Rect]| drawn(over, clips)[0].0 != "under";
        for solid in [
            r##""type":"panel","background":"#102030""##,
            r##""type":"gradient","from":"#102030","to":"#203040""##,
            r##""type":"roundrect","background":"#102030","radius":10"##,
        ] {
            assert!(hidden(solid, &inside), "{solid}");
            // One pixel past its edge, something under it shows.
            assert!(!hidden(solid, &[Rect::new(20, 20, 31, 10)]), "{solid}");
        }
        for open in [
            r##""type":"panel","background":"#102030fe""##,
            r##""type":"gradient","from":"#102030","to":"#20304000""##,
            r##""type":"roundrect","background":"#102030","radius":11"##,
            r##""type":"roundrect","background":"#102030","points":[[0,0],[1,0],[0,1]]"##,
            r##""type":"panel","background":"#102030","visible":false"##,
            r##""type":"panel","background":"#102030","rotate":20"##,
            r##""type":"panel","background":"#102030","lean":20"##,
            r##""type":"panel","background":"#102030","haze":5,"haze_only":true"##,
            r##""type":"label","text":"x""##,
        ] {
            assert!(!hidden(open, &inside), "{open}");
        }
    }

    #[test]
    fn each_part_repainted_is_judged_by_itself() {
        let solid = r##""type":"panel","background":"#102030""##;
        let clips = [Rect::new(20, 20, 10, 10), Rect::new(55, 20, 5, 5)];
        let said = drawn(solid, &clips);
        assert_eq!(said, [("under".into(), 1), ("over".into(), 2)]);
        // More parts than a repaint has are all drawn, and none is lost.
        let many = [clips[0]; MAX_RECTS + 1];
        assert_eq!(drawn(solid, &many).len(), 2);
        assert_eq!(drawn(solid, &many)[0].1, MAX_RECTS + 1);
    }
}
