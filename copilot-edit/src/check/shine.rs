// SPDX-License-Identifier: GPL-3.0-only
//! What a reflection can have wrong with it.

use copilot::Rect;
use copilot::widget::{Kind, MAX_REFLECTION_PIXELS, NodeId, ROOT, Tree};

/// Why reflection `id` shows nothing, if it is one that cannot.
pub(super) fn finding(tree: &Tree, id: NodeId) -> Option<String> {
    let node = tree.get(id)?;
    let Kind::Reflection(look) = &node.kind else {
        return None;
    };
    if !tree.reflects(id) {
        return Some(format!(
            "Too large to be worked out, so it is not drawn. Make it smaller: up to {} pixels in all, softness included.",
            MAX_REFLECTION_PIXELS
        ));
    }
    let mut above = node.parent;
    while let Some(holder) = above {
        let turn = tree.turn(holder);
        if turn.contents && !turn.is_none() {
            return Some(
                "Inside a group that rotates its contents, where reflections are not drawn. Move it out of the group."
                    .to_string(),
            );
        }
        above = tree.get(holder)?.parent;
    }
    let sees = look.sees(tree.absolute_rect(id)?);
    let of: Rect = tree.absolute_rect(look.source.unwrap_or(ROOT))?;
    if !sees.intersects(of) {
        return Some(match &look.of {
            Some(name) => format!(
                "\"{name}\" is not on the side this reflects, so nothing shows. Move the box beside it, or move the image."
            ),
            None => "What it reflects is past the edge of the screen, so nothing shows. Move the box, or pick another side."
                .to_string(),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_reflection_that_cannot_show_says_why() {
        let said = |shine: &str, around: &str| {
            let a = crate::tests::app(
                &format!(
                    r#"{{"width":2400,"height":900,"root":{{"type":"panel","rect":[0,0,2400,900],"name":"root","children":[
                    {{"type":"panel","rect":[100,100,200,50],"name":"lit"}},
                    {{"type":"panel","rect":[0,0,2400,900]{around},"children":[{{"type":"reflection"{shine}}}]}}]}}}}"#
                ),
                "root",
            );
            assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
            let tree = a.preview.tree.as_ref().unwrap();
            let last = copilot::widget::NodeId(tree.len() as u32 - 1);
            super::finding(tree, last).unwrap_or_default()
        };
        assert_eq!(said(r#","rect":[100,150,200,50],"of":"lit""#, ""), "");
        assert!(said(r#","rect":[100,400,200,50],"of":"lit""#, "").contains("not on the side"));
        assert!(said(r#","rect":[0,0,2400,900]"#, "").contains("Too large"));
        assert!(said(r#","rect":[0,0,200,50]"#, "").contains("past the edge"));
        assert!(
            said(
                r#","rect":[100,150,200,50]"#,
                r#","rotate":9,"rotate_contents":true"#
            )
            .contains("rotates its contents")
        );
    }
}
