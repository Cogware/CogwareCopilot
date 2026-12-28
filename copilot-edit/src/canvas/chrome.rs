// SPDX-License-Identifier: GPL-3.0-only
//! Canvas context and navigation, separate from gestures which edit the scene.

use crate::{App, Pane};

/// How fast the wheel zooms: the exponent applied per point scrolled.
const WHEEL_ZOOM_RATE: f32 = 0.004;

impl App {
    /// A notice above the canvas when the preview is not what the source
    /// says, and nothing otherwise.
    pub(super) fn canvas_header(&mut self, ui: &mut egui::Ui) {
        let Some(error) = self.preview.error.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            let warning = if self.preview.tree.is_some() {
                "Source error: showing the last valid scene"
            } else {
                "Source error"
            };
            ui.colored_label(egui::Color32::YELLOW, warning)
                .on_hover_text(error);
            if ui.button("Show source").clicked() {
                self.pane = Pane::Source;
            }
        });
        ui.separator();
    }

    /// The selection's name, place and size, for the status bar.
    pub(crate) fn selection_readout(&self) -> Option<String> {
        let mut text = self.selection_label()?;
        if let Some(rect) = self
            .selected
            .and_then(|id| self.preview.tree.as_ref()?.get(id).map(|n| n.rect))
        {
            text.push_str(&format!(
                "   X {}  Y {}   {} × {}",
                rect.left(),
                rect.top(),
                rect.size.w,
                rect.size.h
            ));
        }
        Some(text)
    }

    /// The message shown in place of a preview that has never been drawn.
    pub(super) fn canvas_empty(&self, ui: &egui::Ui, area: egui::Rect) {
        let text = "No preview";
        let galley = ui.painter().layout(
            text.into(),
            egui::FontId::proportional(15.0),
            ui.visuals().weak_text_color(),
            area.width().max(1.0),
        );
        ui.painter().galley(
            area.center() - galley.size() * 0.5,
            galley,
            ui.visuals().weak_text_color(),
        );
    }

    /// Wheel zoom and middle-button pan. Returns whether a pan is under way.
    pub(super) fn canvas_navigation(
        &mut self,
        ui: &egui::Ui,
        area: egui::Rect,
        extent: (u32, u32),
        scale: f32,
    ) -> bool {
        if !ui.is_enabled() {
            return false;
        }
        let ctx = ui.ctx();
        let over_canvas = ctx
            .pointer_latest_pos()
            .filter(|p| area.contains(*p) && ctx.layer_id_at(*p) == Some(ui.layer_id()));
        if let Some(pos) = over_canvas {
            let wheel = ctx.input(|i| i.smooth_scroll_delta.y);
            if wheel.abs() > 0.01 {
                self.camera.zoom_at(
                    (pos.x, pos.y),
                    (wheel * WHEEL_ZOOM_RATE).exp(),
                    extent,
                    (area.min.x, area.min.y),
                    (area.width(), area.height()),
                );
            }
        }
        // Capture only a middle press begun on this canvas, so a pan can
        // continue beyond its edge without taking a neighbouring panel's drag.
        let id = ui.id().with("canvas middle pan");
        let (pressed, down, delta) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Middle),
                i.pointer.button_down(egui::PointerButton::Middle),
                i.pointer.delta(),
            )
        });
        let mut panning = ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
        if pressed {
            panning = over_canvas.is_some();
        }
        panning &= down;
        ctx.data_mut(|d| d.insert_temp(id, panning));
        if panning {
            if !pressed {
                self.camera.pan_by((delta.x, delta.y), scale);
            }
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        panning
    }
}
