// SPDX-License-Identifier: GPL-3.0-only
//! The panels, and the keys that reach them first.
//!
//! Separated from the commands in [`crate::main`] and the menus in
//! [`crate::menu`] so that each panel is a method with a name rather than a
//! block at some depth inside one very long closure, where the only way to
//! tell the source pane from the values pane is to count braces.

use crate::{App, COARSE_NUDGE, Pane};

#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod shot;
mod source;
#[cfg(test)]
mod tests;
mod values;
#[cfg(test)]
mod workflow_tests;

impl App {
    /// Keys handled before any panel sees them.
    ///
    /// Checked first because a focused text field swallows what it is given,
    /// and undo has to work while the caret is in the source pane.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.document_blocked() {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.help_open = true;
        }
        let source_focused =
            ctx.memory(|memory| memory.focused() == Some(egui::Id::new(source::EDITOR_ID)));
        let document_undo = source_focused || !ctx.wants_keyboard_input();
        // Ctrl+Z / Ctrl+Shift+Z, checked before the panels so a text field
        // holding focus does not swallow them.
        let (want_undo, want_redo) = if document_undo {
            ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                    i.consume_key(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::Z,
                    ) | i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y),
                )
            })
        } else {
            (false, false)
        };
        if want_redo {
            self.redo();
        } else if want_undo {
            self.undo();
        }

        self.clipboard_keys(ctx);
        let unfocused = !ctx.wants_keyboard_input() && self.preview.error.is_none();
        if unfocused && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
            self.select_all();
        }
        // Arrow keys nudge the selection, and Shift makes the step coarse.
        // Only when no text field has focus: the source pane is a text editor
        // and its caret has the better claim on an arrow key.
        if self.selected.is_some() && unfocused {
            let step = if ctx.input(|i| i.modifiers.shift) {
                COARSE_NUDGE
            } else {
                1
            };
            let (mut dx, mut dy) = (0, 0);
            ctx.input_mut(|i| {
                dx -= i32::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft));
                dx += i32::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight));
                dy -= i32::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
                dy += i32::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
                dx -= i32::from(i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowLeft));
                dx += i32::from(i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowRight));
                dy -= i32::from(i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp));
                dy += i32::from(i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown));
            });
            if dx != 0 || dy != 0 {
                self.nudge(dx * step, dy * step);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
                self.delete_selected();
            }
            for (key, how) in [
                (egui::Key::H, crate::place::Placement::CenterX),
                (egui::Key::V, crate::place::Placement::CenterY),
            ] {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, key)) {
                    self.arrange_within(how, self.align_target());
                }
            }
            let sizing = egui::Modifiers::COMMAND | egui::Modifiers::ALT;
            if ctx.input_mut(|i| i.consume_key(sizing, egui::Key::C)) {
                self.copy_size();
            }
            if ctx.input_mut(|i| i.consume_key(sizing, egui::Key::V)) {
                self.paste_size();
            }
            // The longer chord first: the plain one would match it too.
            let in_place = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
            if ctx.input_mut(|i| i.consume_key(in_place, egui::Key::D)) {
                self.duplicate_selected(true);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
                self.duplicate_selected(false);
            }
            // Escape clears the selection, as it does in every other editor.
            // A text field with focus takes Escape for itself first, which is
            // why this sits inside the no-focus check.
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.select(None);
            }
        }
        // Saving is not gated on a selection, and belongs wherever the caret
        // is: losing an edit because a text field had focus is the one thing a
        // save shortcut exists to prevent.
        if ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::S,
            )
        }) {
            self.save_as();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.choose_document();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
            self.new_doc = Some(crate::newdoc::NewDoc::default());
        }
    }

    /// Keep connection progress visible even when its window is closed.
    fn link_light(&mut self, ui: &mut egui::Ui) {
        let activity = self.uploader.activity();
        let uploading = activity.is_some();
        let (colour, text) = activity
            .map(|text| (None, text))
            .unwrap_or_else(|| link_status(self.monitor.link_state()));
        if let Some(colour) = colour {
            ui.colored_label(colour, "\u{25cf}");
        } else {
            ui.spinner();
        }
        ui.label(text);
        if ui
            .button(if uploading {
                "Upload details…"
            } else {
                "Connections…"
            })
            .on_hover_text(if uploading {
                "Show upload progress or cancel the current operation."
            } else {
                crate::menu::CONNECTIONS_HINT
            })
            .clicked()
        {
            if uploading {
                self.uploader.open(self.uploader.sending_rig());
            } else {
                self.monitor.open();
            }
        }
    }

    /// The bottom bar: the link light, the last status line, and any assets
    /// the scene asked for that could not be read.
    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.link_light(ui);
                ui.separator();
                ui.label(&self.status);
                for m in &self.preview.missing {
                    ui.colored_label(egui::Color32::from_rgb(255, 160, 0), format!("Missing {m}"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.preview.tree.is_some() {
                        let (w, h) = self.preview.scene_size();
                        ui.weak(format!("{w} × {h}"));
                    }
                    if let Some(selection) = self.selection_readout() {
                        ui.separator();
                        ui.label(selection);
                    }
                });
            });
        });
    }

    /// The tabbed pane holding the properties, the source and the preview
    /// values.
    fn side_pane(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("side")
            .default_width(460.0)
            // Capped, because the panel remembers the width its contents
            // asked for: one overlong row would widen it for good.
            .width_range(320.0..=620.0)
            .resizable(true)
            .show(ctx, |ui| {
                if self.document_blocked() {
                    ui.disable();
                }
                // Shaping a curve takes the pane as it takes the canvas: the
                // widget's other properties are held until Done.
                if self.curve.is_some() {
                    egui::ScrollArea::vertical().show(ui, |ui| self.curve_pane(ui));
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.pane, Pane::Props, "Properties");
                    ui.selectable_value(&mut self.pane, Pane::Source, "Source");
                    ui.selectable_value(&mut self.pane, Pane::Values, "Values")
                        .on_hover_text("Readings for the preview. Nothing here is saved.");
                });
                ui.separator();
                match self.pane {
                    Pane::Props => self.properties_pane(ui),
                    Pane::Source => self.source_pane(ui),
                    Pane::Values => self.values_pane(ui),
                }
            });
    }
}

impl App {
    /// Draw one frame of the whole window.
    pub(crate) fn frame(&mut self, ctx: &egui::Context) {
        let now_us = self.started.elapsed().as_micros() as u64;
        let delta_us = now_us.saturating_sub(self.last_us);
        self.last_us = now_us;
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.document_title()));
        self.driver.tick(delta_us);

        // Order matters: the shortcuts run before any panel can take focus,
        // and the docked panels claim their edges before the canvas is told
        // what space is left. The outliner runs before the side pane so a
        // hovered row is known to the preview, and the preview last so it
        // has the final say on what is hovered.
        // Before anything else: a close request has to be vetoed in the
        // frame it arrives, or the window is already gone.
        self.close_guard(ctx);
        // While a curve is being shaped the toolbar is that mode's own, and
        // the shortcuts below it -- delete, nudge, duplicate -- belong to a
        // selection the mode has taken over.
        if self.curve.is_some() {
            self.curve_toolbar(ctx);
        } else {
            self.shortcuts(ctx);
            self.toolbar(ctx);
        }
        self.status_bar(ctx);
        // Drawn before the canvas so a push in flight keeps its frame even
        // while the document underneath is being edited. The text is fetched
        // only when somebody starts an upload.
        {
            let text = self.text.clone();
            let broken = self.preview.error.is_some();
            // The rig is its own document. Sending the canvas text under the
            // rig's kind writes a scene over the rig on the card, which the
            // board then cannot parse and falls back from -- so which one is
            // going decides which text is fetched, not just which kind.
            let rig_text = self.rig.as_ref().map(|r| r.text.clone());
            let preview = &self.preview;
            // Sent down the link the monitor already holds, and only while
            // somebody asked for it: this writes the car's gauge table, so it
            // is not something to do quietly in the background.
            // Driving or sweeping, either one: a sweep run only on the
            // preview proves the preview, and what somebody wants proved is
            // that the needle on the glass reaches both ends of its scale.
            if self.driver.enabled
                && self.driver.to_car
                && (self.driver.driving || self.driver.sweep)
            {
                self.monitor.feed(&self.driver.readings());
            }
            self.monitor.show(ctx, self.uploader.busy());
            self.uploader
                .show(ctx, self.monitor.busy(), move |sending_rig| {
                    if sending_rig {
                        // Checked the same way a scene is: a rig that will not
                        // parse is not a rig, and the card holds only one.
                        let text = rig_text?;
                        return copilot::rig::parse(&text)
                            .ok()
                            .map(|_| (text.into_bytes(), Vec::new()));
                    }
                    // The same rule `save` follows: a scene that will not parse
                    // is not a scene, and sending one would put a display in a
                    // state nobody could see to fix.
                    (!broken && !text.is_empty()).then(|| (text.into_bytes(), preview.fonts()))
                });
        }
        // Above the canvas and below the toolbar: the loom has to be read
        // against the scene it is driven by, not from a tab away.
        self.gpio_strip(ctx);
        self.outliner(ctx);
        self.side_pane(ctx);
        // A fresh selection has now been shown to the tree and the text;
        // the preview, which runs last, is where the next one is made.
        self.reveal = false;
        self.resolution_dialog(ctx);
        self.new_dialog(ctx);
        self.new_rig_dialog(ctx);
        if !self.document_blocked() {
            self.modes_window(ctx);
            self.pins_window(ctx);
            self.menus_window(ctx);
            self.check_window(ctx);
            self.card_window(ctx);
            self.scale_window(ctx);
            self.repeat_window(ctx);
        }
        self.switch_prompt(ctx);
        self.canvas(ctx, now_us, delta_us);
        self.document_prompt(ctx);
        self.help_window(ctx);

        // Animation and sweeping both need a steady repaint; egui is
        // otherwise event-driven and would show a frozen frame.
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

fn link_status(state: crate::upload::ui::LinkState) -> (Option<egui::Color32>, String) {
    use crate::upload::ui::LinkState;
    const GREEN: egui::Color32 = egui::Color32::from_rgb(90, 200, 110);
    const AMBER: egui::Color32 = egui::Color32::from_rgb(255, 170, 40);
    const GREY: egui::Color32 = egui::Color32::from_rgb(130, 130, 130);

    match state {
        LinkState::Off => (Some(GREY), "Not connected".to_string()),
        LinkState::Connecting { what } => (None, what),
        LinkState::Open { what, heard } => match heard {
            // Two seconds is well beyond the server's normal response time.
            Some(age) if age.as_secs_f32() < 2.0 => (Some(GREEN), format!("Connected to {what}")),
            Some(age) => (
                Some(AMBER),
                format!(
                    "Connected to {what} · no response for {:.0}s",
                    age.as_secs_f32()
                ),
            ),
            None => (
                Some(AMBER),
                format!("Connected to {what} · waiting for first response"),
            ),
        },
    }
}
