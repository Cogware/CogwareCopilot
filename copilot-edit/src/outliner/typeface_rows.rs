// SPDX-License-Identifier: GPL-3.0-only
//! A label's typeface rows: a TrueType file, and the size, width and weight
//! its atlas is cut at.

use std::path::PathBuf;

use super::typeface::{BOLDEST, Cut, FaceError, SIZES, Shown, WIDTHS, face_of};

/// What the rows ask for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Ask {
    /// A typeface file is to be chosen, and cut like this once it is; the
    /// face is whatever file is picked.
    Choose(Cut),
    /// The typeface at this path, which is the one in use, is to be cut like
    /// this instead.
    Recut(Cut, PathBuf),
}

/// Where the sentence about the last typeface that could not be cut is kept
/// for the widget whose rows are scoped under `scope`.
pub(super) fn error_id(scope: egui::Id) -> egui::Id {
    scope.with("typeface-error")
}

/// Draw the rows for a label showing `shown`, with `error` under them.
///
/// A box being dragged or typed in holds its value here and asks only when
/// it is let go, because every value asked for is an atlas written to disk.
pub(super) fn rows(ui: &mut egui::Ui, shown: &Shown, error: Option<&str>) -> Option<Ask> {
    let mut ask = None;
    match shown {
        Shown::Unsaved => {
            ui.weak(
                "Save the scene to pick a typeface: its atlas is written to a fonts folder \
                 beside the scene.",
            );
        }
        Shown::Plain { size } => {
            ui.horizontal(|ui| {
                ui.label("Typeface");
                if choose(ui, "Typeface…").clicked() {
                    ask = Some(Ask::Choose(Cut {
                        face: String::new(),
                        size: *size,
                        width: 100,
                        bold: 0,
                    }));
                }
            });
        }
        Shown::Made { cut, source } => {
            let file = source
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let draft = ui.id().with("typeface-draft");
            let mut next = ui.data(|d| d.get_temp::<Cut>(draft)).unwrap_or(cut.clone());
            let mut boxes: Vec<egui::Response> = Vec::new();
            egui::Grid::new("typeface")
                .min_col_width(super::section::LABELS)
                .num_columns(2)
                .spacing([8.0, 5.0])
                .show(ui, |ui| {
                    ui.label("Typeface");
                    if choose(ui, &file).clicked() {
                        ask = Some(Ask::Choose(cut.clone()));
                    }
                    ui.end_row();
                    ui.label("Size");
                    boxes.push(
                        ui.add(
                            egui::DragValue::new(&mut next.size)
                                .range(SIZES.0..=SIZES.1)
                                .speed(0.2)
                                .suffix(" px"),
                        ),
                    );
                    ui.end_row();
                    ui.label("Width").on_hover_text(
                        "How wide the letters are for their height: 0.7 for a condensed face, \
                         1.3 for an extended one.",
                    );
                    let mut width = f32::from(next.width) / 100.0;
                    boxes.push(
                        ui.add(
                            egui::DragValue::new(&mut width)
                                .range(f32::from(WIDTHS.0) / 100.0..=f32::from(WIDTHS.1) / 100.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        ),
                    );
                    next.width = (width * 100.0).round() as u16;
                    ui.end_row();
                    ui.label("Weight")
                        .on_hover_text("Pixels every stroke is thickened by.");
                    boxes.push(
                        ui.add(
                            egui::DragValue::new(&mut next.bold)
                                .range(0..=BOLDEST)
                                .speed(0.05)
                                .suffix(" px bolder"),
                        ),
                    );
                    ui.end_row();
                });
            let held = boxes.iter().any(|r| r.dragged() || r.has_focus());
            let let_go = boxes.iter().any(|r| r.drag_stopped() || r.lost_focus());
            let changed = boxes.iter().any(egui::Response::changed);
            if let_go || (changed && !held) {
                ui.data_mut(|d| d.remove::<Cut>(draft));
                if next != *cut && ask.is_none() {
                    ask = Some(Ask::Recut(next, source.clone()));
                }
            } else if held {
                ui.data_mut(|d| d.insert_temp(draft, next));
            } else {
                ui.data_mut(|d| d.remove::<Cut>(draft));
            }
        }
    }
    if let Some(error) = error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    ask
}

impl crate::App {
    /// Do what the rows asked, or nothing when the file dialog is cancelled.
    pub(super) fn answer_typeface(&mut self, ask: Ask) -> Option<Result<(), FaceError>> {
        let (cut, ttf) = match ask {
            Ask::Recut(cut, source) => (cut, source),
            Ask::Choose(mut cut) => {
                let mut dialog = rfd::FileDialog::new().add_filter("Typeface", &["ttf", "otf"]);
                // Where the scene's own typefaces already are, when it has any.
                if let Some(dir) = self.fonts_dir().filter(|d| d.is_dir()) {
                    dialog = dialog.set_directory(dir);
                }
                let ttf = dialog.pick_file()?;
                cut.face = face_of(&ttf);
                (cut, ttf)
            }
        };
        Some(self.set_typeface(&ttf, &cut))
    }
}

/// The button that opens the file dialog, saying where the atlas goes.
fn choose(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.button(text).on_hover_text(
        "Choose a TrueType or OpenType file. The editor cuts a bitmap atlas from it at the size \
         below into the fonts folder beside the scene, and the atlas is what the display reads.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merely_showing_the_rows_asks_for_nothing() {
        let ctx = egui::Context::default();
        let cut = Cut {
            face: "hack".into(),
            size: 20,
            width: 100,
            bold: 0,
        };
        let all = [
            Shown::Unsaved,
            Shown::Plain { size: 24 },
            Shown::Made {
                cut,
                source: "fonts/Hack.ttf".into(),
            },
        ];
        for shown in all {
            for _ in 0..3 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        assert_eq!(rows(ui, &shown, Some("A sentence.")), None);
                    });
                });
            }
        }
    }
}
