// SPDX-License-Identifier: GPL-3.0-only
//! The source pane: the scene file as text, with the selection's objects tinted.

use std::ops::Range;

use copilot::widget::NodeId;

use crate::App;
use crate::canvas::Gesture;

/// The text field's id, which the shortcuts ask after to know when the caret is in the source.
pub(super) const EDITOR_ID: &str = "scene_source_editor";

/// The tint behind the selected widget's source.
///
/// The same magenta as the outline on the preview, faint enough to read
/// through: the two are the same fact shown in two places.
const SOURCE_TINT: egui::Color32 = egui::Color32::from_rgba_premultiplied(64, 0, 64, 64);

impl App {
    /// Where `id` lives in the text, as a byte range.
    fn span_of(&self, id: NodeId) -> Option<Range<usize>> {
        let path = self.node_path(id)?;
        let span = copilot::scene::locate(&self.text, &path)?;
        Some(span.start..span.end)
    }

    /// The scene file, as text, with the selection's source tinted.
    ///
    /// Every selected widget's object is tinted, and a fresh selection
    /// scrolls the primary's into view.
    pub(super) fn source_pane(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = &self.preview.error {
            ui.colored_label(egui::Color32::from_rgb(255, 176, 64), "Syntax error");
            ui.label("Fix the source below before editing widgets or saving. The preview may show the last valid version.");
            ui.collapsing("Error details", |ui| {
                ui.monospace(error);
            });
        } else {
            ui.small(
                "Edit the scene as text. Changes update the preview; Ctrl+Z undoes your edits.",
            );
        }
        ui.separator();
        let marks: Vec<Range<usize>> = self
            .members()
            .into_iter()
            .filter(|_| self.preview.error.is_none())
            .filter_map(|id| self.span_of(id))
            .collect();
        let reveal = self.reveal.then(|| marks.first().cloned()).flatten();
        // Scrolls both ways and never wraps: a wrapped line of JSON reads
        // as two lines, and the indentation that makes a scene file
        // legible is the first thing wrapping destroys.
        egui::ScrollArea::both().show(ui, |ui| {
            // Kept from before the field runs, because by the time it reports
            // a change the text is already the new one, and undo needs the
            // old one. A few kilobytes a frame, which is nothing.
            let before = self.text.clone();
            let mut layouter = |ui: &egui::Ui, text: &str, _wrap_width: f32| {
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let color = ui.visuals().text_color();
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = f32::INFINITY;
                for (range, tinted) in pieces(text.len(), &marks) {
                    let Some(piece) = text.get(range) else {
                        continue;
                    };
                    job.append(
                        piece,
                        0.0,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color,
                            background: if tinted {
                                SOURCE_TINT
                            } else {
                                egui::Color32::TRANSPARENT
                            },
                            ..Default::default()
                        },
                    );
                }
                ui.fonts(|f| f.layout_job(job))
            };
            let out = egui::TextEdit::multiline(&mut self.text)
                .id(egui::Id::new(EDITOR_ID))
                .code_editor()
                .desired_width(f32::INFINITY)
                .desired_rows(40)
                .layouter(&mut layouter)
                .show(ui);
            if let Some(range) = reveal {
                // The galley counts characters, and the span counts bytes.
                let at = egui::text::CCursor::new(
                    before[..range.start.min(before.len())].chars().count(),
                );
                let row = out
                    .galley
                    .pos_from_ccursor(at)
                    .translate(out.galley_pos.to_vec2());
                // Vertically only: the rect asked for hugs the left margin,
                // so the pane does not also slide sideways to the
                // indentation.
                let target = egui::Rect::from_min_max(
                    egui::pos2(out.galley_pos.x, row.min.y - 48.0),
                    egui::pos2(out.galley_pos.x + 1.0, row.max.y + 48.0),
                );
                ui.scroll_to_rect(target, Some(egui::Align::Center));
            }
            let r = out.response;
            if r.changed() {
                // Typing is undone a word at a time: every keystroke as its
                // own step made Ctrl+Z useless, and the whole session as one
                // step made it dangerous.
                let ends = word_boundary(&before, &self.text);
                self.begin_edit_from(Some(Gesture { id: r.id, ends }), before);
                self.dirty = true;
                // Re-parsed on every keystroke. The scene files this targets
                // are a few kilobytes; the cost is invisible and it is what
                // makes the preview never stale.
                self.reload();
            }
        });
    }
}

/// Whether an edit to the source text ends the word being typed.
///
/// Inserting one letter or digit continues it; anything else -- a space, a
/// bracket, a paste, a deletion -- ends it, so the next keystroke starts a
/// new undo step.
pub(super) fn word_boundary(before: &str, after: &str) -> bool {
    if after.len() != before.len() + 1 {
        return true;
    }
    let at = before
        .bytes()
        .zip(after.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(before.len());
    !after
        .get(at..)
        .and_then(|s| s.chars().next())
        .is_some_and(char::is_alphanumeric)
}

/// `0..len` cut into pieces, each saying whether it lies inside one of
/// `marks`.
///
/// Marks may overlap -- a selected panel and a selected child of it -- so
/// every cut lands on a mark's edge and a piece is never half inside one.
pub(super) fn pieces(len: usize, marks: &[Range<usize>]) -> Vec<(Range<usize>, bool)> {
    let mut cuts: Vec<usize> = vec![0, len];
    cuts.extend(
        marks
            .iter()
            .flat_map(|m| [m.start, m.end])
            .filter(|&c| c <= len),
    );
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter(|w| w[1] > w[0])
        .map(|w| {
            let tinted = marks.iter().any(|m| m.start <= w[0] && w[1] <= m.end);
            (w[0]..w[1], tinted)
        })
        .collect()
}
