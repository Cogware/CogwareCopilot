// SPDX-License-Identifier: GPL-3.0-only
//! What a digital readout can have wrong with it.

use copilot::widget::readout::{BLANK, Bars, Field, MAX_CELLS};
use copilot::widget::{Kind, NodeId};

/// What is wrong with a readout whose digits do not fit their cells as
/// asked: they are drawn cut down to fit, or not at all, without a word.
pub(super) fn finding(tree: &copilot::widget::Tree, id: NodeId) -> Option<String> {
    let Kind::SevenSeg {
        text,
        thickness,
        digits,
        style,
        ..
    } = &tree.get(id)?.kind
    else {
        return None;
    };
    let at = tree.absolute_rect(id)?;
    let mut cells = [BLANK; MAX_CELLS];
    let field = Field::of(text, *digits, &mut cells)?;
    let Some(bars) = Bars::of(at, field.cells, *thickness, style) else {
        return Some("Its box is too small to show anything. Make it larger.".to_string());
    };
    if !bars.has_digit() {
        return Some(format!(
            "Each digit has {} x {} px, which is too small for any digit. Make the box larger or show fewer digits.",
            bars.block_w, at.size.h
        ));
    }
    bars.cramped.then(|| {
        format!(
            "Its digits do not fit their {} x {} px cells as set, so they are drawn thinner, less inset or less slanted. Make the box larger, or reduce the segment thickness, inset, slant or digit width.",
            bars.block_w, at.size.h
        )
    })
}

#[cfg(test)]
mod tests {
    fn said(readout: &str) -> Vec<String> {
        let scene = format!(
            r##"{{"width":400,"height":200,"root":{{"type":"panel","rect":[0,0,400,200],"name":"root","children":[
            {{"type":"sevenseg","text":" 55","digits":3,"bind":{{"gauge":"VSS"}},{readout}}}]}}}}"##
        );
        let a = crate::tests::app(&scene, "root");
        super::super::scene_findings(&a.preview)
            .into_iter()
            .map(|(_, text, _)| text)
            .collect()
    }

    #[test]
    fn a_readout_with_no_room_for_its_digits_is_reported() {
        let roomy = said(r#""rect":[20,20,275,160],"thickness":16"#);
        assert!(roomy.is_empty(), "{roomy:?}");
        let tight = said(
            r##""rect":[20,20,275,160],"thickness":16,"backing":"#3a2507ff","backing_gap":4,"pad":10,"slant":5"##,
        );
        assert!(tight.iter().any(|t| t.contains("do not fit")), "{tight:?}");
        let tiny = said(r#""rect":[20,20,12,160],"thickness":2"#);
        assert!(tiny.iter().any(|t| t.contains("too small")), "{tiny:?}");
    }
}
