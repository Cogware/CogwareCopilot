// SPDX-License-Identifier: GPL-3.0-only
//! The Light and depth rows every widget has: the haze off what is lit, the
//! shadow it casts, and the shaded edge of something set back.

use copilot::widget::shadow::{Depth, MAX_SPREAD, Shadow};

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::{self, controls};

/// How far a shadow falls when the box is first ticked, in pixels.
const SHADOW_START: u32 = 6;

/// How far a haze spreads when the box is first ticked, in pixels.
const HAZE_START: u32 = 8;

/// How far a wash of light spreads when the box is first ticked, in pixels.
const SPILL_START: u32 = 60;

/// How wide a sunk edge is when the box is first ticked, in pixels.
const SUNK_START: u32 = 10;

/// The fields these rows write, each of which goes to the whole selection.
pub(super) const FIELDS: &[&str] = &[
    "haze",
    "haze_only",
    "haze_strength",
    "haze_color",
    "haze_core",
    "spill",
    "spill_strength",
    "spill_color",
    "shadow",
    "shadow_color",
    "shadow_blur",
    "sunk",
    "sunk_color",
];

/// Draw the rows and return at most one source edit.
pub(super) fn rows(
    ui: &mut egui::Ui,
    shadow: Option<Shadow>,
    depth: Depth,
) -> Option<(&'static str, String, Option<Gesture>)> {
    let mut edit = None;
    let spread = Some((1.0, f64::from(MAX_SPREAD)));
    egui::Grid::new("props-depth")
        .min_col_width(super::section::LABELS)
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            // Each effect is a box to tick and then its own rows: nought is
            // "none", and a box says so better than a nought does.
            ui.label("Haze").on_hover_text(
                "A soft glow round whatever is lit, as a lamp or a fluorescent display has \
                 behind glass. Dark parts give off none.",
            );
            let mut hazy = depth.glow > 0;
            if ui.checkbox(&mut hazy, "").changed() {
                let px = if hazy { HAZE_START } else { 0 };
                edit = Some(("haze", px.to_string(), None));
            }
            ui.end_row();
            if depth.glow > 0 {
                ui.label("Haze spread");
                let mut px = depth.glow;
                let r = controls::number(ui, &mut px, 1.0, " px", spread);
                if committed(&r) {
                    edit = Some(("haze", px.to_string(), gesture(&r)));
                }
                ui.end_row();
                ui.label("Haze strength");
                // To the two places it is written with, not the byte it is kept as.
                let mut strength = (f32::from(depth.glow_strength) / 2.55).round() / 100.0;
                let r = controls::number(ui, &mut strength, 0.01, "", Some((0.0, 1.0)));
                if committed(&r) {
                    edit = Some(("haze_strength", format!("{strength:.2}"), gesture(&r)));
                }
                ui.end_row();
                ui.label("Haze colour").on_hover_text(
                    "Ticked, the haze is this colour instead of the colour of what casts it: \
                     a purer green round pale green digits, as a fluorescent display has.",
                );
                if let Some(e) = optional_colour(ui, "haze_color", depth.glow_color) {
                    edit = Some(e);
                }
                ui.end_row();
                ui.label("Haze core").on_hover_text(
                    "Gathers the haze in against what casts it: bright at the edge with a \
                     faint tail out to the spread. 0 fades evenly.",
                );
                let mut core = (f32::from(depth.glow_core) / 2.55).round() / 100.0;
                let r = controls::number(ui, &mut core, 0.01, "", Some((0.0, 1.0)));
                if committed(&r) {
                    edit = Some(("haze_core", format!("{core:.2}"), gesture(&r)));
                }
                ui.end_row();
                ui.label("Haze only").on_hover_text(
                    "Draws the haze and not the widget: light lying on a surface, such as a \
                     lamp's reflection on the shelf under it.",
                );
                let mut only = depth.glow_only;
                if ui.checkbox(&mut only, "").changed() {
                    edit = Some(("haze_only", only.to_string(), None));
                }
                ui.end_row();
            }

            ui.label("Light spill").on_hover_text(
                "A wide wash of light round the widget's box: what a lamp throws on the \
                 plate round it. A lamp's follows how brightly it is lit, so it comes and \
                 goes with the lamp's data source.",
            );
            let mut spills = depth.spill > 0;
            if ui.checkbox(&mut spills, "").changed() {
                let px = if spills { SPILL_START } else { 0 };
                edit = Some(("spill", px.to_string(), None));
            }
            ui.end_row();
            if depth.spill > 0 {
                ui.label("Spill spread");
                let mut px = depth.spill;
                let r = controls::number(ui, &mut px, 1.0, " px", spread);
                if committed(&r) {
                    edit = Some(("spill", px.to_string(), gesture(&r)));
                }
                ui.end_row();
                ui.label("Spill strength");
                let mut strength = (f32::from(depth.spill_strength) / 2.55).round() / 100.0;
                let r = controls::number(ui, &mut strength, 0.01, "", Some((0.0, 2.0)))
                    .on_hover_text("Above 1 the faint outer part of the wash is brightened; where it is brightest it stays as it is.");
                if committed(&r) {
                    edit = Some(("spill_strength", format!("{strength:.2}"), gesture(&r)));
                }
                ui.end_row();
                ui.label("Spill colour")
                    .on_hover_text("Ticked, the wash is this colour instead of the lamp's own.");
                if let Some(e) = optional_colour(ui, "spill_color", depth.spill_color) {
                    edit = Some(e);
                }
                ui.end_row();
            }

            ui.label("Shadow").on_hover_text(
                "Cast away from the scene's light. On something printed over a display, it \
                 is what lifts the print off the display.",
            );
            let mut casts = shadow.is_some();
            if ui.checkbox(&mut casts, "").changed() {
                let distance = if casts { SHADOW_START } else { 0 };
                edit = Some(("shadow", distance.to_string(), None));
            }
            ui.end_row();
            if let Some(cast) = shadow {
                ui.label("Shadow distance");
                let mut distance = cast.distance;
                let r = controls::number(ui, &mut distance, 1.0, " px", Some((1.0, 256.0)));
                if committed(&r) {
                    edit = Some(("shadow", distance.to_string(), gesture(&r)));
                }
                ui.end_row();
                ui.label("Shadow softness")
                    .on_hover_text("How far its edge fades. 0 is a hard edge.");
                let mut soft = depth.soft;
                let r = controls::number(
                    ui,
                    &mut soft,
                    1.0,
                    " px",
                    Some((0.0, f64::from(MAX_SPREAD))),
                );
                if committed(&r) {
                    edit = Some(("shadow_blur", soft.to_string(), gesture(&r)));
                }
                ui.end_row();
                ui.label("Shadow colour")
                    .on_hover_text("Alpha sets how much shows through it.");
                let mut color = cast.color;
                if let Some(g) = controls::colour(ui, &mut color) {
                    edit = Some(("shadow_color", inspect::Value::Color(color).to_scene(), g));
                }
                ui.end_row();
            }

            ui.label("Sunk edge").on_hover_text(
                "Shades the inside edge, as a window cut in a thicker face is shaded by the \
                 face. Drawn over whatever is inside.",
            );
            let mut sunk = depth.sunk > 0;
            if ui.checkbox(&mut sunk, "").changed() {
                let px = if sunk { SUNK_START } else { 0 };
                edit = Some(("sunk", px.to_string(), None));
            }
            ui.end_row();
            if depth.sunk > 0 {
                ui.label("Edge width");
                let mut px = depth.sunk;
                let r = controls::number(ui, &mut px, 1.0, " px", spread);
                if committed(&r) {
                    edit = Some(("sunk", px.to_string(), gesture(&r)));
                }
                ui.end_row();
                ui.label("Edge shade");
                let mut color = depth.sunk_color;
                if let Some(g) = controls::colour(ui, &mut color) {
                    edit = Some(("sunk_color", inspect::Value::Color(color).to_scene(), g));
                }
                ui.end_row();
            }
        });
    edit
}

/// A colour that may be left to follow the widget: a box to tick, and the
/// colour once it is. An empty value asks for the field to be taken off.
fn optional_colour(
    ui: &mut egui::Ui,
    field: &'static str,
    now: Option<copilot::Color>,
) -> Option<(&'static str, String, Option<Gesture>)> {
    let mut edit = None;
    ui.horizontal(|ui| {
        ui.push_id(field, |ui| {
            let mut own = now.is_some();
            if ui.checkbox(&mut own, "").changed() {
                let value = if own {
                    inspect::Value::Color(copilot::Color::WHITE).to_scene()
                } else {
                    String::new()
                };
                edit = Some((field, value, None));
            }
            if let Some(mut color) = now
                && let Some(g) = controls::colour(ui, &mut color)
            {
                edit = Some((field, inspect::Value::Color(color).to_scene(), g));
            }
        });
    });
    edit
}
