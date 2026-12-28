// SPDX-License-Identifier: GPL-3.0-only
//! The two long sides of a bank, each shaped as a line of free points.

use copilot::widget::Kind;

/// The two edges: the button's label, the field it writes and what it says
/// when asked.
pub(crate) const EDGES: [(&str, &str, &str); 2] = [
    (
        "Edit near edge…",
        "edge_near",
        "The side the cells stand on: the bottom of a bank running rightwards, the left of \
         one stacking upwards. Shape it and each cell's foot is cut along the line.",
    ),
    (
        "Edit far edge…",
        "edge_far",
        "The side the cells reach towards. Shape it and each cell's end is cut along the \
         line, so the bank follows a curve printed round it.",
    ),
];

/// Whether `field` is one of a bank's edges.
pub(super) fn is_edge(field: &str) -> bool {
    EDGES.iter().any(|(_, name, _)| *name == field)
}

/// The handles of the edge `field` names on a bank, or `None` when `field`
/// is not an edge or `kind` is not a bank. An edge not yet shaped starts as
/// the side of the box it replaces.
pub(super) fn of(kind: &Kind, field: &str) -> Option<Vec<(f32, f32)>> {
    let Kind::SegBar {
        edges, vertical, ..
    } = kind
    else {
        return None;
    };
    let (points, near) = match field {
        "edge_near" => (&edges.near, true),
        "edge_far" => (&edges.far, false),
        _ => return None,
    };
    if points.len() >= 2 {
        return Some(points.clone());
    }
    Some(match (*vertical, near) {
        (false, true) => vec![(0.0, 1.0), (1.0, 1.0)],
        (false, false) => vec![(0.0, 0.0), (1.0, 0.0)],
        (true, true) => vec![(0.0, 0.0), (0.0, 1.0)],
        (true, false) => vec![(1.0, 0.0), (1.0, 1.0)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank(extra: &str) -> Kind {
        let source = format!(
            r##"{{"width":10,"height":10,"root":{{"type":"segbar","rect":[0,0,10,10]{extra}}}}}"##
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        tree.get(id).unwrap().kind.clone()
    }

    #[test]
    fn an_edge_not_yet_shaped_starts_as_the_side_of_the_box_it_replaces() {
        let level = bank("");
        assert_eq!(of(&level, "edge_near"), Some(vec![(0.0, 1.0), (1.0, 1.0)]));
        assert_eq!(of(&level, "edge_far"), Some(vec![(0.0, 0.0), (1.0, 0.0)]));
        let upright = bank(r#","vertical":true"#);
        assert_eq!(
            of(&upright, "edge_near"),
            Some(vec![(0.0, 0.0), (0.0, 1.0)])
        );
        assert_eq!(of(&upright, "edge_far"), Some(vec![(1.0, 0.0), (1.0, 1.0)]));
    }

    #[test]
    fn a_shaped_edge_is_its_own_points_and_a_profile_is_not_an_edge() {
        let shaped = bank(r#","edge_far":[[0,0.5],[0.5,0.2],[1,0]]"#);
        assert_eq!(of(&shaped, "edge_far").map(|p| p.len()), Some(3));
        assert_eq!(of(&shaped, "profile"), None);
        assert!(is_edge("edge_near") && !is_edge("points"));
    }
}
