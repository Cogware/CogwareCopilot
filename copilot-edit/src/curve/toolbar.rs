// SPDX-License-Identifier: GPL-3.0-only
//! The curve mode's actions and point readout, kept reachable in narrow windows.

use crate::App;

impl App {
    /// The mode's actions, in place of the layout toolbar until Done.
    pub(crate) fn curve_toolbar(&mut self, ctx: &egui::Context) {
        let Some(curve) = self.curve.as_ref() else {
            return;
        };
        let (picked, least) = (curve.picked, self.curve_least());
        let points = self.curve_handles();
        let editable = self.preview.error.is_none();
        let can_remove =
            editable && points.len() > least && picked.is_some_and(|i| i < points.len());
        let can_undo = self.undo.len() > curve.history_start;
        let can_redo = curve.redo_steps > 0 && !self.redo.is_empty();
        let (mut done, mut add, mut remove, mut undo, mut redo, mut fit) =
            (false, false, false, false, false, false);
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            if self.document_blocked() {
                ui.disable();
            }
            ui.horizontal_wrapped(|ui| {
                done = ui.button("Done").clicked();
                ui.separator();
                undo = ui
                    .add_enabled(can_undo, egui::Button::new("Undo"))
                    .clicked();
                redo = ui
                    .add_enabled(can_redo, egui::Button::new("Redo"))
                    .clicked();
                ui.separator();
                add = ui
                    .add_enabled(editable, egui::Button::new("Add point"))
                    .on_hover_text("Halfway from the selected point to the next.")
                    .clicked();
                remove = ui
                    .add_enabled(
                        can_remove,
                        egui::Button::new("Remove point").wrap_mode(egui::TextWrapMode::Extend),
                    )
                    .on_hover_text(if points.len() <= least {
                        "The shape needs every point it has left."
                    } else if picked.is_none() {
                        "Select a point first."
                    } else {
                        "Delete"
                    })
                    .clicked();
                ui.separator();
                fit = ui
                    .button("Fit")
                    .on_hover_text("Show the whole widget again.")
                    .clicked();
                ui.weak("Wheel zooms · middle-drag pans");
            });
            if !editable {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    "Source error: choose Done and correct it.",
                );
            }
        });
        if fit && let Some(curve) = self.curve.as_mut() {
            curve.refit();
        }
        if add {
            self.add_curve_point();
        } else if remove {
            self.delete_curve_point();
        } else if undo || redo {
            if undo {
                self.undo();
            } else {
                self.redo();
            }
            if let Some(curve) = self.curve.as_mut() {
                curve.pick(None);
                curve.drag = None;
                if undo {
                    curve.redo_steps += 1;
                } else {
                    curve.redo_steps = curve.redo_steps.saturating_sub(1);
                }
            }
        }
        if done {
            self.finish_curve();
        }
    }

    /// Insert a point halfway between the picked one and its neighbour.
    pub(super) fn add_curve_point(&mut self) {
        if self.preview.error.is_some() {
            return;
        }
        let Some(curve) = self.curve.as_ref() else {
            return;
        };
        let picked = curve.picked;
        let mut points = self.curve_handles();
        let (at, point) = match points.len() {
            0 => (0, (0.5, 0.5)),
            1 => {
                let x = if points[0].0 < 0.5 { 0.75 } else { 0.25 };
                (1, (x, 0.5))
            }
            n => {
                let i = picked.unwrap_or(n - 2).min(n - 2);
                (
                    i + 1,
                    (
                        (points[i].0 + points[i + 1].0) / 2.0,
                        (points[i].1 + points[i + 1].1) / 2.0,
                    ),
                )
            }
        };
        let mut corners = self.curve_corners();
        if let Some(corners) = corners.as_mut() {
            corners.insert(at.min(corners.len()), self.usual_corner());
        }
        points.insert(at, point);
        if let Some(curve) = self.curve.as_mut() {
            curve.pick(Some(at));
            curve.drag = None;
        }
        self.write_curve(&points, corners.as_deref(), None);
    }

    /// Keep the mode's undo boundary on the same snapshot when the next
    /// edit is about to push the oldest one off a full stack.
    pub(super) fn reserve_curve_history(&mut self) {
        if self.undo.len() == crate::history::UNDO_LIMIT
            && self.gesture.is_none()
            && let Some(curve) = self.curve.as_mut()
        {
            curve.history_start = curve.history_start.saturating_sub(1);
        }
    }
}
