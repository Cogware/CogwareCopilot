// SPDX-License-Identifier: GPL-3.0-only
//! The Layout rows every widget has: where it is, how big, how far it leans
//! or turns, and how its edges are drawn.

use copilot::widget::Node;

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::controls;

/// The label for an `antialias` choice.
fn smoothing_title(value: &str) -> &str {
    match value {
        "inherit" => "Inherit",
        "on" => "On",
        "off" => "Off",
        other => other,
    }
}

/// Draw the rows and return at most one source edit.
pub(super) fn rows(
    ui: &mut egui::Ui,
    node: &Node,
    hold: copilot::widget::hold::Hold,
    turn: copilot::widget::turn::Turn,
    centre: &mut Option<crate::place::Placement>,
) -> Option<(&'static str, String, Option<Gesture>)> {
    let mut edit = None;
    egui::Grid::new("props-layout")
        .min_col_width(super::section::LABELS)
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            let r = node.rect;
            let (mut x, mut y) = (r.left(), r.top());
            let (mut w, mut h) = (r.size.w, r.size.h);
            let mut changed: Option<Option<Gesture>> = None;
            let mut note = |r: egui::Response| {
                if committed(&r) {
                    changed = Some(gesture(&r));
                }
            };
            ui.label("Position")
                .on_hover_text("From the parent's top-left corner.");
            ui.horizontal(|ui| {
                ui.label("X");
                note(controls::number(ui, &mut x, 1.0, "", None));
                ui.label("Y");
                note(controls::number(ui, &mut y, 1.0, "", None));
            });
            ui.end_row();
            ui.label("Size");
            ui.horizontal(|ui| {
                ui.label("W");
                note(controls::number(ui, &mut w, 1.0, "", None));
                ui.label("H");
                note(controls::number(ui, &mut h, 1.0, "", None));
            });
            ui.end_row();
            if let Some(g) = changed {
                edit = Some(("rect", format!("[{x}, {y}, {w}, {h}]"), g));
            }
            // A reflection lies as the surface it is in does.
            if !matches!(node.kind, copilot::widget::Kind::Reflection(_)) {
                ui.label("Lean").on_hover_text(
                    "Tips the widget over inside its box, as the bars of an eighties digital dash \
                 lean, up to 60° either way. The room comes out of its width. Goes to \
                 everything selected.",
                );
                let mut lean = i32::from(node.lean);
                let most = f64::from(copilot::render::lean::MAX_LEAN);
                let leaned = controls::number(ui, &mut lean, 1.0, "°", Some((-most, most)));
                if committed(&leaned) {
                    edit = Some(("lean", lean.to_string(), gesture(&leaned)));
                }
                ui.end_row();
                ui.label("Rotate").on_hover_text(
                    "Turns the widget about the middle of its box, clockwise, in whole degrees: a \
                 bank of bars set at an angle, a word up the side of a gauge. Position, size \
                 and the outline shown here are of the widget before it is turned. Goes to \
                 everything selected.",
                );
                let mut degrees = i32::from(turn.degrees);
                let turned = controls::number(ui, &mut degrees, 1.0, "°", Some((-360.0, 360.0)));
                if committed(&turned) {
                    edit = Some(("rotate", degrees.to_string(), gesture(&turned)));
                }
                ui.end_row();
            }
            // What a widget does to what is inside it, offered where there
            // is something inside or it is already set.
            let holds = !node.children.is_empty();
            if (holds && node.lean != 0) || hold.lean {
                ui.label("Lean contents").on_hover_text(
                    "Leans everything inside with it, as one picture: lay a gauge out upright \
                     and tilt it once. The contents are drawn only inside this box.\n\
                     Scene field: lean_contents",
                );
                let mut on = hold.lean;
                if ui.checkbox(&mut on, "").changed() {
                    edit = Some(("lean_contents", on.to_string(), None));
                }
                ui.end_row();
            }
            if (holds && !turn.is_none()) || turn.contents {
                ui.label("Rotate contents").on_hover_text(
                    "Turns everything inside with it, as one picture: lay a gauge out level and \
                     turn it once. The contents are drawn only inside this box.\n\
                     Scene field: rotate_contents",
                );
                let mut on = turn.contents;
                if ui.checkbox(&mut on, "").changed() {
                    edit = Some(("rotate_contents", on.to_string(), None));
                }
                ui.end_row();
            }
            if holds || hold.clip {
                ui.label("Clip contents").on_hover_text(
                    "Draws what is inside only within this widget's outline: its points, its \
                     rounded corners, or its box.\nScene field: clip",
                );
                let mut on = hold.clip;
                if ui.checkbox(&mut on, "").changed() {
                    edit = Some(("clip", on.to_string(), None));
                }
                ui.end_row();
            }
            ui.label("Centre");
            ui.horizontal(|ui| {
                use crate::place::Placement;
                for (label, key, how) in [
                    ("Across", "Alt+H", Placement::CenterX),
                    ("Down", "Alt+V", Placement::CenterY),
                ] {
                    if ui
                        .button(label)
                        .on_hover_text(format!("In its parent. {key}"))
                        .clicked()
                    {
                        *centre = Some(how);
                    }
                }
            });
            ui.end_row();
            ui.label("Visible");
            let mut visible = node.visible;
            if ui.checkbox(&mut visible, "").changed() {
                edit = Some(("visible", visible.to_string(), None));
            }
            ui.end_row();

            // Three states, not two: a widget usually draws the way its
            // parent does, and "inherit" is how it goes back to that
            // after being set one way.
            ui.label("Smooth edges");
            let now = match node.antialias {
                None => "inherit",
                Some(true) => "on",
                Some(false) => "off",
            };
            let mut picked = now;
            egui::ComboBox::from_id_salt("antialias")
                .selected_text(smoothing_title(now))
                .show_ui(ui, |ui| {
                    for option in ["inherit", "on", "off"] {
                        ui.selectable_value(&mut picked, option, smoothing_title(option));
                    }
                });
            if picked != now {
                edit = Some(("antialias", picked.to_string(), None));
            }
            ui.end_row();
        });
    edit
}
