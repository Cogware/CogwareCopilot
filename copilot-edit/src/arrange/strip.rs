// SPDX-License-Identifier: GPL-3.0-only
//! The row of arranging tools under the toolbar: lining up, spacing and
//! sizing, one press each, for whatever is selected.

use super::Within;
use crate::App;
use crate::menu::Command;
use crate::place::Placement;

/// What a button in the row is drawn as.
#[derive(Clone, Copy)]
enum Icon {
    /// Two bars against a line: which way the line runs, and where along
    /// the bars it sits, 0.0 at their start to 1.0 at their end.
    Align { upright: bool, at: f32 },
    /// Three bars with equal gaps, side by side or stacked.
    Space { stacked: bool },
}

/// The buttons that line things up, in the order they are drawn.
const ALIGN: [(Icon, Placement, &str); 6] = [
    (
        Icon::Align {
            upright: true,
            at: 0.0,
        },
        Placement::Left,
        "Line up left edges",
    ),
    (
        Icon::Align {
            upright: true,
            at: 0.5,
        },
        Placement::CenterX,
        "Centre left to right (Alt+H)",
    ),
    (
        Icon::Align {
            upright: true,
            at: 1.0,
        },
        Placement::Right,
        "Line up right edges",
    ),
    (
        Icon::Align {
            upright: false,
            at: 0.0,
        },
        Placement::Top,
        "Line up top edges",
    ),
    (
        Icon::Align {
            upright: false,
            at: 0.5,
        },
        Placement::CenterY,
        "Centre top to bottom (Alt+V)",
    ),
    (
        Icon::Align {
            upright: false,
            at: 1.0,
        },
        Placement::Bottom,
        "Line up bottom edges",
    ),
];

/// A button showing `icon`.
fn button(ui: &mut egui::Ui, icon: Icon, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 22.0), egui::Sense::click());
    let visuals = ui.style().interact(&response);
    let paint = ui.painter();
    paint.rect(rect, 3.0, visuals.weak_bg_fill, visuals.bg_stroke);
    let ink = visuals.fg_stroke.color;
    let area = rect.shrink2(egui::vec2(6.0, 4.0));
    // Drawn for a line running up the button, and turned for the other three.
    let turned = |upright: bool, along: f32, across: f32, len: f32, thick: f32| {
        if upright {
            egui::Rect::from_min_size(
                egui::pos2(area.min.x + along, area.min.y + across),
                egui::vec2(len, thick),
            )
        } else {
            egui::Rect::from_min_size(
                egui::pos2(area.min.x + across, area.min.y + along),
                egui::vec2(thick, len),
            )
        }
    };
    match icon {
        Icon::Align { upright, at } => {
            let (run, depth) = if upright {
                (area.width(), area.height())
            } else {
                (area.height(), area.width())
            };
            let bars = [(run, 0.12), (run * 0.55, 0.62)];
            for (len, down) in bars {
                let bar = turned(upright, (run - len) * at, depth * down, len, depth * 0.26);
                paint.rect_filled(bar, 0.0, ink);
            }
            let line = turned(upright, (run - 1.0) * at, -2.0, 1.0, depth + 4.0);
            paint.rect_filled(line, 0.0, ink.gamma_multiply(0.6));
        }
        Icon::Space { stacked } => {
            let (run, depth) = if stacked {
                (area.height(), area.width())
            } else {
                (area.width(), area.height())
            };
            for (k, tall) in [0.9, 0.6, 0.9].into_iter().enumerate() {
                let along = (run - 3.0) * k as f32 / 2.0;
                let bar = turned(
                    !stacked,
                    depth * (1.0 - tall) / 2.0,
                    along,
                    depth * tall,
                    3.0,
                );
                paint.rect_filled(bar, 0.0, ink);
            }
        }
    }
    response.on_hover_text(hint).clicked()
}

impl App {
    /// What an align lines the selection up against: the choice made in the
    /// row, or without one the widget selected last when there are several
    /// and the container when there is one.
    pub(crate) fn align_target(&self) -> Within {
        let several = !self.extra.is_empty();
        match self.tools.align_to {
            Some(Within::Selection) | None if several => Within::Selection,
            Some(Within::Display) => Within::Display,
            _ => Within::Parent,
        }
    }

    /// The arranging row. Greyed out with nothing selected rather than
    /// hidden, so the canvas does not jump as the selection comes and goes.
    pub(crate) fn arrange_strip(&mut self, ui: &mut egui::Ui, enabled: bool) -> Option<Command> {
        let mut command = None;
        let several = !self.extra.is_empty();
        let target = self.align_target();
        ui.add_enabled_ui(enabled, |ui| {
            ui.label("Align");
            for (icon, how, hint) in ALIGN {
                if button(ui, icon, hint) {
                    command = Some(Command::Arrange(how, target));
                }
            }
            ui.label("to");
            let name = |w: Within| match w {
                Within::Selection => "Last selected",
                Within::Parent => "Container",
                Within::Display => "Display",
            };
            egui::ComboBox::from_id_salt("align-to")
                .selected_text(name(target))
                .show_ui(ui, |ui| {
                    for (w, hint) in [
                        (
                            Within::Selection,
                            "The widget selected last stays put and the others line up with it.",
                        ),
                        (Within::Parent, "The widget each one sits inside."),
                        (Within::Display, "The whole display."),
                    ] {
                        let offered = several || w != Within::Selection;
                        let picked = ui
                            .add_enabled(offered, egui::SelectableLabel::new(target == w, name(w)))
                            .on_hover_text(hint)
                            .on_disabled_hover_text("Select two or more widgets.");
                        if picked.clicked() {
                            self.tools.align_to = Some(w);
                        }
                    }
                });
        });
        ui.separator();
        ui.add_enabled_ui(enabled && self.extra.len() >= 2, |ui| {
            ui.label("Space evenly")
                .on_disabled_hover_text("Select three or more widgets.");
            for (stacked, hint) in [
                (
                    false,
                    "Equal gaps left to right. The two end ones stay put.",
                ),
                (true, "Equal gaps top to bottom. The two end ones stay put."),
            ] {
                if button(ui, Icon::Space { stacked }, hint) {
                    command = Some(Command::Distribute(stacked));
                }
            }
        });
        ui.separator();
        ui.add_enabled_ui(enabled && several, |ui| {
            for (label, height) in [("Same width", false), ("Same height", true)] {
                if ui
                    .button(label)
                    .on_hover_text("As the widget selected last.")
                    .on_disabled_hover_text("Select two or more widgets.")
                    .clicked()
                {
                    command = Some(Command::MatchSize(height));
                }
            }
        });
        ui.separator();
        ui.add_enabled_ui(enabled, |ui| {
            if ui
                .button("Scale…")
                .on_hover_text(
                    "Scale what is selected and everything inside it. Dragging a corner of a \
                     group does the same; hold Alt to do it to a single widget.",
                )
                .clicked()
            {
                command = Some(Command::Scale);
            }
            if ui
                .button("Repeat…")
                .on_hover_text("Copies in a row or column, a fixed step apart.")
                .clicked()
            {
                command = Some(Command::Repeat);
            }
        });
        command
    }
}
