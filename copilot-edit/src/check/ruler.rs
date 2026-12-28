// SPDX-License-Identifier: GPL-3.0-only
//! What a ruler beside a bar can have wrong with it.

use copilot::widget::{Kind, NodeId};

/// What is wrong with a ruler that graduates a bar: its marks are drawn
/// only inside its own box, and a box that stops short of the bar's side
/// cuts them off without a word.
pub(super) fn finding(tree: &copilot::widget::Tree, id: NodeId) -> Option<String> {
    let Kind::Ruler(ruler) = &tree.get(id)?.kind else {
        return None;
    };
    let track = ruler.track.as_ref()?;
    let own = tree.absolute_rect(id)?;
    let bar = track.rect.translate(own.left(), own.top());
    // Marks reach down or right unless flipped, and a mark is at least as
    // long as a minor tick past its clearance.
    let reach = (ruler.offset + ruler.length.max(1)) as i32;
    let side = match (track.vertical, ruler.flip) {
        (true, false) => copilot::Point {
            x: bar.right() + reach - 1,
            y: bar.top(),
        },
        (true, true) => copilot::Point {
            x: bar.left() - reach,
            y: bar.top(),
        },
        (false, false) => copilot::Point {
            x: bar.left(),
            y: bar.bottom() + reach - 1,
        },
        (false, true) => copilot::Point {
            x: bar.left(),
            y: bar.top() - reach,
        },
    };
    // A bar cut to curves or laid along a path has its marks inside its
    // own box, so that is the box the ruler has to cover.
    let covered = if track.edges.is_empty() && track.path.is_none() {
        own.contains(side)
    } else {
        own.contains_rect(bar)
    };
    (!covered).then(|| {
        format!(
            "Its box does not reach the side of \"{}\" its marks stand on, so they are cut off. Use Fit box to the bar in its properties.",
            ruler.follows.as_deref().unwrap_or_default()
        )
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_ruler_whose_box_stops_short_of_its_bar_is_reported() {
        let scene = |ruler: &str| {
            format!(
                r##"{{"width":200,"height":200,"root":{{"type":"panel","rect":[0,0,200,200],"name":"root","children":[
                {{"type":"bar","name":"fuel","rect":[50,20,20,150],"vertical":true,"bind":{{"gauge":"FUEL_LEVEL","max":100}}}},
                {{"type":"ruler","rect":{ruler},"follows":"fuel","length":8}}]}}}}"##
            )
        };
        let said = |ruler: &str| {
            let a = crate::tests::app(&scene(ruler), "root");
            super::super::scene_findings(&a.preview)
                .into_iter()
                .filter(|(_, text, _)| text.contains("cut off"))
                .count()
        };
        assert_eq!(
            said("[70, 20, 40, 150]"),
            0,
            "beside the bar, where the marks are"
        );
        assert_eq!(said("[0, 20, 40, 150]"), 1, "on the wrong side of it");
        assert_eq!(said("[40, 10, 80, 170]"), 0, "round all of it");
    }

    #[test]
    fn a_ruler_along_a_path_bar_has_to_cover_the_bars_box() {
        let scene = |ruler: &str| {
            format!(
                r##"{{"width":200,"height":200,"root":{{"type":"panel","rect":[0,0,200,200],"name":"root","children":[
                {{"type":"sweep","name":"revs","rect":[40,40,120,80],"points":[[0,1],[0.6,0],[1,0]]}},
                {{"type":"ruler","rect":{ruler},"follows":"revs","length":8}}]}}}}"##
            )
        };
        let said = |ruler: &str| {
            let a = crate::tests::app(&scene(ruler), "root");
            super::super::scene_findings(&a.preview)
                .into_iter()
                .filter(|(_, text, _)| text.contains("cut off"))
                .count()
        };
        assert_eq!(said("[20, 20, 160, 120]"), 0, "round all of it");
        assert_eq!(said("[40, 120, 120, 40]"), 1, "only under it");
        // And it is one of the bars a ruler's properties offer to graduate.
        let a = crate::tests::app(&scene("[20, 20, 160, 120]"), "root");
        let offered: Vec<String> = a.named_bars().into_iter().map(|(name, _)| name).collect();
        assert_eq!(offered, ["revs"]);
    }
}
