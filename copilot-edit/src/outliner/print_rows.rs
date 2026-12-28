// SPDX-License-Identifier: GPL-3.0-only
//! The rows of print that lights: a label, a line or a filled shape with a
//! second colour for when it is not lit.

use copilot::widget::Kind;
use copilot::widget::shadow::Lit;

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::{Value, controls};

/// What the rows ask for: a field and its new text, empty to take the field
/// off, with the gesture it belongs to.
type Edit = (&'static str, String, Option<Gesture>);

/// Draw the rows for `kind`, which has the two colours `lit` if it has two,
/// and return at most one source edit. Nothing is drawn for a kind that is
/// not print.
pub(super) fn rows(ui: &mut egui::Ui, kind: &Kind, lit: Option<Lit>) -> Option<Edit> {
    let (color, _) = kind.ink()?;
    let Some(lit) = lit else {
        return ui
            .small_button("Add unlit colour")
            .on_hover_text(
                "A second colour this takes while it is not lit, as a legend printed on a \
                 lamp has. Lit or unlit under Data then switches it from a reading.\n\
                 Scene field: off",
            )
            .clicked()
            .then(|| ("off", Value::Color(Lit::dimmed(color)).to_scene(), None));
    };
    let mut edit = None;
    egui::Grid::new("props-print")
        .min_col_width(super::section::LABELS)
        .num_columns(2)
        .spacing([8.0, 5.0])
        .show(ui, |ui| {
            ui.label("Unlit colour");
            let mut off = lit.off;
            if let Some(g) = controls::colour(ui, &mut off) {
                edit = Some(("off", Value::Color(off).to_scene(), g));
            }
            ui.end_row();
            ui.label("Lit").on_hover_text(
                "Which of its two colours it shows when no data is arriving.\nScene field: lit",
            );
            let mut on = lit.on;
            let r = ui.checkbox(&mut on, "");
            if committed(&r) {
                edit = Some(("lit", Value::Flag(on).to_scene(), gesture(&r)));
            }
            ui.end_row();
        });
    if ui.small_button("Remove unlit colour").clicked() {
        edit = Some(("off", String::new(), None));
    }
    edit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(text: &str) -> (Kind, Option<Lit>) {
        let source = format!(r#"{{"width":10,"height":10,"root":{{"rect":[0,0,10,10],{text}}}}}"#);
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        (tree.get(id).unwrap().kind.clone(), tree.lit(id))
    }

    /// Draw the rows once with nothing pressed.
    fn shown(kind: &Kind, lit: Option<Lit>) -> (Option<Edit>, bool) {
        let ctx = egui::Context::default();
        let (mut edit, mut drew) = (None, false);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let before = ui.cursor().top();
                edit = rows(ui, kind, lit);
                drew = ui.cursor().top() > before;
            });
        });
        (edit, drew)
    }

    #[test]
    fn only_print_has_the_rows_and_showing_them_changes_nothing() {
        let (label, none) = widget(r#""type":"label","text":"OIL""#);
        assert_eq!(shown(&label, none), (None, true), "a button to add one");
        let (label, lit) = widget(r##""type":"label","text":"OIL","off":"#202020ff""##);
        assert!(lit.is_some());
        assert_eq!(shown(&label, lit), (None, true));
        let (bar, none) = widget(r#""type":"bar""#);
        assert_eq!(shown(&bar, none), (None, false), "a bar is not print");
    }
}
