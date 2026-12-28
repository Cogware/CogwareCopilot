// SPDX-License-Identifier: GPL-3.0-only
//! What a widget told to cut, lean or turn its contents can have wrong with it.

use copilot::widget::{NodeId, Tree};

/// What is wrong with how `id` holds its children, if anything: a setting
/// that does nothing as the widget stands is one somebody meant to work.
pub(super) fn finding(tree: &Tree, id: NodeId) -> Option<String> {
    let (node, hold, turn) = (tree.get(id)?, tree.hold(id), tree.turn(id));
    if (hold.clip || hold.lean || turn.contents) && node.children.is_empty() {
        return Some(
            "Set to clip, lean or rotate its contents, and has nothing inside it. Drag the widgets it should hold onto it in the list."
                .to_string(),
        );
    }
    if hold.lean && node.lean == 0 {
        return Some(
            "Lean contents is on, but its own lean is 0, so nothing leans. Give it a lean in Layout."
                .to_string(),
        );
    }
    if turn.contents && turn.is_none() {
        return Some(
            "Rotate contents is on, but its own rotation is 0, so nothing turns. Give it a Rotate in Layout."
                .to_string(),
        );
    }
    if !turn.is_none() && tree.turn_bytes(id) == 0 {
        return Some(
            "Too large to be rotated, so it is drawn as it stands. Rotate a smaller widget."
                .to_string(),
        );
    }
    // A group leans inside its own box, so what is laid out past the part
    // left upright slides out of the box and is cut off.
    if hold.lean
        && let Some(narrow) = upright_width(node.rect, node.lean)
        && let Some(child) = node.children.iter().filter_map(|c| tree.get(*c)).find(|c| {
            c.rect.left() < 0
                || c.rect.right() > narrow
                || c.rect.bottom() > node.rect.size.h as i32
        })
    {
        return Some(format!(
            "Leaning takes room from its width: only the left {narrow} px stay inside it, and \"{}\" reaches past that, so part of it is cut off. Make this widget wider.",
            crate::describe_node(child)
        ));
    }
    None
}

/// How much of a box `rect` is left upright once it leans by `degrees`:
/// the width less the height times the tangent of the lean.
fn upright_width(rect: copilot::Rect, degrees: i8) -> Option<i32> {
    let slope = (f64::from(degrees).to_radians()).tan().abs();
    let narrow = f64::from(rect.size.w) - (f64::from(rect.size.h) * slope).ceil();
    (narrow >= 1.0).then_some(narrow as i32)
}

#[cfg(test)]
mod tests {
    fn said(widget: &str) -> Vec<String> {
        let source = format!(
            r##"{{"width":400,"height":300,"root":{{"type":"panel","rect":[0,0,400,300],"name":"root","children":[{widget}]}}}}"##
        );
        let a = crate::tests::app(&source, "root");
        super::super::scene_findings(&a.preview)
            .into_iter()
            .map(|(_, text, _)| text)
            .filter(|text| ["ean", "clip", "otat"].iter().any(|w| text.contains(w)))
            .collect()
    }

    const INSIDE: &str =
        r#""children":[{"type":"bar","rect":[10,10,60,80],"bind":{"gauge":"RPM","max":7000}}]"#;

    #[test]
    fn a_hold_that_does_nothing_is_reported_and_one_that_works_is_not() {
        assert_eq!(
            said(r#"{"type":"panel","rect":[0,0,200,100],"clip":true}"#).len(),
            1
        );
        let upright =
            format!(r#"{{"type":"panel","rect":[0,0,200,100],"lean_contents":true,{INSIDE}}}"#);
        assert!(said(&upright)[0].contains("own lean is 0"));
        let level = format!(
            r#"{{"type":"panel","rect":[0,0,200,100],"rotate_contents":true,"clip":true,{INSIDE}}}"#
        );
        assert!(said(&level)[0].contains("own rotation is 0"));
        let huge = said(r#"{"type":"panel","rect":[0,0,1200,800],"rotate":20,"name":"ean"}"#);
        assert!(
            huge.iter().any(|t| t.contains("Too large to be rotated")),
            "{huge:?}"
        );
        let fine = format!(
            r#"{{"type":"panel","rect":[0,0,200,100],"lean":10,"lean_contents":true,"rotate":10,"rotate_contents":true,"clip":true,{INSIDE}}}"#
        );
        assert!(said(&fine).is_empty(), "{:?}", said(&fine));
    }

    #[test]
    fn contents_laid_out_past_the_upright_part_of_a_leaning_group_are_reported() {
        // 100 tall at 30 degrees takes 58 of the 120, leaving 62: the bar
        // ends at 70.
        let narrow = format!(
            r#"{{"type":"panel","rect":[0,0,120,100],"lean":30,"lean_contents":true,{INSIDE}}}"#
        );
        let all = said(&narrow);
        assert!(all.len() == 1 && all[0].contains("left 62 px"), "{all:?}");
    }
}
