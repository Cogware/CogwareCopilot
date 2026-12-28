// SPDX-License-Identifier: GPL-3.0-only
//! The rows of the sketch pane that take typed dimensions: an edge's length
//! and angle, lining points up, and the notch tool.

use super::sketch::Point;
use super::tools::{self, Notch};
use crate::canvas::{Gesture, committed, gesture};

/// The edge arriving at `at` from `from`, as a length and an angle that can
/// be typed. Returns where the point should go when either is changed.
pub(super) fn edge_rows(
    ui: &mut egui::Ui,
    from: Point,
    at: Point,
    span: Point,
) -> Option<(Point, Option<Gesture>)> {
    let (mut length, mut angle) = tools::polar(from, at, span);
    let mut moved = None;
    ui.label("From previous")
        .on_hover_text("The edge from the point before this one.");
    ui.horizontal(|ui| {
        let l = ui.add(
            egui::DragValue::new(&mut length)
                .range(0.0..=16384.0)
                .max_decimals(1)
                .suffix(" px"),
        );
        let a = ui
            .add(
                egui::DragValue::new(&mut angle)
                    .range(0.0..=360.0)
                    .max_decimals(1)
                    .suffix("°"),
            )
            .on_hover_text("0° points right, 90° up.");
        for r in [l, a] {
            if committed(&r) {
                moved = Some((tools::from_polar(from, length, angle, span), gesture(&r)));
            }
        }
    });
    ui.end_row();
    moved
}

/// The row offered with several points selected. Returns `false` to bring
/// them level with the one last clicked, `true` to stand them in line with it.
pub(super) fn align_row(ui: &mut egui::Ui) -> Option<bool> {
    let mut asked = None;
    ui.label("Align");
    ui.horizontal(|ui| {
        if ui
            .button("Level")
            .on_hover_text("Give the selected points the height of the one last clicked.")
            .clicked()
        {
            asked = Some(false);
        }
        if ui
            .button("In line")
            .on_hover_text("Put the selected points directly above or below the one last clicked.")
            .clicked()
        {
            asked = Some(true);
        }
    });
    ui.end_row();
    asked
}

/// The notch tool's rows. Returns whether the cut was asked for.
pub(super) fn notch_rows(ui: &mut egui::Ui, notch: &mut Notch, ready: bool) -> bool {
    ui.label("Notch")
        .on_hover_text("Cut into the middle of the edge after the selected point.");
    ui.horizontal(|ui| {
        for (title, value, low, hint) in [
            (
                "W",
                &mut notch.width,
                1.0,
                "Width of the opening along the edge.",
            ),
            (
                "D",
                &mut notch.depth,
                -4096.0,
                "Depth into the shape. Negative raises a tab.",
            ),
            (
                "T",
                &mut notch.taper,
                0.0,
                "How far each side leans in. Half the width makes a V.",
            ),
        ] {
            ui.label(title);
            ui.add(
                egui::DragValue::new(value)
                    .range(low..=4096.0)
                    .max_decimals(0),
            )
            .on_hover_text(hint);
        }
    });
    ui.end_row();
    ui.label("");
    let cut = ui
        .add_enabled(ready, egui::Button::new("Cut notch"))
        .on_disabled_hover_text(
            "Select the point the edge starts from, or drag an edge to select it.",
        )
        .clicked();
    ui.end_row();
    cut
}
