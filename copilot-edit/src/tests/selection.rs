// SPDX-License-Identifier: GPL-3.0-only
//! Picking, deselecting, climbing to a parent, and where a new widget lands.

use super::*;

#[test]
fn a_click_on_the_background_selects_nothing() {
    // The document root covers the whole scene, so a bare hit test answers
    // it for every click that lands on nothing else, and there would be no
    // way to end up with nothing selected.
    let a = app(DOC, "loose");
    assert_eq!(a.pick(copilot::Point { x: 90, y: 90 }), None);
    assert_eq!(
        a.pick(copilot::Point { x: 52, y: 5 }),
        a.preview.tree.as_ref().and_then(|t| t.find("loose"))
    );
}

#[test]
fn deselecting_clears_the_selection_and_says_so() {
    let mut a = app(DOC, "loose");
    a.run(menu::Command::Deselect);
    assert_eq!(a.selected, None);
    assert!(a.status.contains("nothing selected"), "{}", a.status);
}

#[test]
fn select_parent_climbs_and_stops_at_the_document_root() {
    let mut a = app(DOC, "inner");
    let name = |a: &App| {
        a.selected
            .and_then(|id| a.preview.tree.as_ref()?.get(id)?.name.clone())
    };
    a.select_parent();
    assert_eq!(name(&a).as_deref(), Some("box"));
    a.select_parent();
    assert_eq!(name(&a).as_deref(), Some("root"));
    a.select_parent();
    assert_eq!(
        name(&a).as_deref(),
        Some("root"),
        "it climbed past the document"
    );
    assert!(a.status.contains("Nothing above"), "{}", a.status);
}

#[test]
fn adding_with_nothing_selected_goes_into_the_root_and_selects_it() {
    let mut a = app(DOC, "loose");
    a.selected = None;
    a.add_child("led");
    assert_eq!(shape(&a).len(), 5, "{}", a.status);
    assert_eq!(
        shape(&a)[4].0,
        2,
        "the new widget is not a child of the root"
    );
    let picked = a
        .selected
        .and_then(|id| a.preview.tree.as_ref()?.get(id).map(|n| kind_name(&n.kind)));
    assert_eq!(picked, Some("led"), "the new widget was not selected");
}

#[test]
fn every_kind_the_add_menu_offers_builds() {
    // The failure this catches is a starter whose fields the parser rejects:
    // the menu item would add a widget and the preview would go red.
    //
    // Counted as children of the root rather than as nodes in the tree,
    // because a starter may bring its own: a pager arrives with two pages,
    // since a pager with one page is a panel and shows nothing a swipe does.
    let before = app(DOC, "root");
    let was = root_children(&before);
    for kind in menu::kinds() {
        let mut a = app(DOC, "root");
        a.add_child(kind);
        assert!(a.preview.error.is_none(), "{kind}: {:?}", a.preview.error);
        assert_eq!(
            root_children(&a),
            was + 1,
            "{kind} added something other than one widget: {}",
            a.status
        );
    }
}

/// How many widgets hang directly off the document's root panel.
fn root_children(a: &App) -> usize {
    a.preview
        .tree
        .as_ref()
        .and_then(|t| Some(t.get(t.find("root")?)?.children.len()))
        .unwrap_or(0)
}
