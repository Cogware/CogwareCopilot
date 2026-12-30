// SPDX-License-Identifier: GPL-3.0-only
//! The row only a reflection has: which widget it is of.

use copilot::widget::reflection::Reflection;
use copilot::widget::{Kind, NodeId, Tree};

const ALL: &str = "Everything beside it";

/// Every name a reflection could be given, in the order of the list.
fn names(tree: &Tree) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for node in (1..tree.len() as u32).filter_map(|i| tree.get(NodeId(i))) {
        if let Some(name) = node.name.as_deref()
            && !matches!(node.kind, Kind::Reflection(_))
            && !name.is_empty()
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    out
}

/// The row. `Some(Some(name))` is a widget picked, as the scene writes it,
/// and `Some(None)` is everything picked, which is the field taken off.
pub(super) fn row(ui: &mut egui::Ui, look: &Reflection, tree: &Tree) -> Option<Option<String>> {
    let now = look.of.as_deref().filter(|name| !name.is_empty());
    let mut picked = now;
    ui.horizontal(|ui| {
        ui.label("Reflects").on_hover_text(
            "Everything beside this box, or one widget and what is inside it. Give a widget a \
             name to have it listed here.\nScene field: of",
        );
        egui::ComboBox::from_id_salt("reflection-of")
            .selected_text(now.unwrap_or(ALL))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut picked, None, ALL);
                for name in names(tree) {
                    ui.selectable_value(&mut picked, Some(name), name);
                }
            });
    });
    (picked != now)
        .then(|| picked.map(|name| crate::inspect::Value::Text(name.to_owned()).to_scene()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_reflection_is_offered_what_has_a_name_and_is_not_one() {
        let a = crate::tests::app(
            r#"{"width":90,"height":90,"root":{"type":"panel","rect":[0,0,90,90],"name":"root","children":[
            {"type":"bar","rect":[0,0,9,9],"name":"revs"},{"type":"bar","rect":[0,9,9,9]},
            {"type":"reflection","rect":[0,20,9,9],"name":"shine","of":"revs"}]}}"#,
            "shine",
        );
        assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
        assert_eq!(
            super::names(a.preview.tree.as_ref().unwrap()),
            ["root", "revs"]
        );
    }
}
