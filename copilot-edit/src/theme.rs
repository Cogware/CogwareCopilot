// SPDX-License-Identifier: GPL-3.0-only
//! How the editor looks: one place for its colours, type and spacing.
//!
//! Dark and flat, so the scene on the canvas is the brightest thing in the
//! window, with one amber accent for whatever is selected or switched on.

use egui::{Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

/// Panels and the bars along the window's edges.
const PANEL: Color32 = Color32::from_rgb(27, 28, 31);
/// Windows and menus, a step lighter so they lift off the panels.
const RAISED: Color32 = Color32::from_rgb(35, 37, 41);
/// Text boxes and the canvas surround, darker than anything around them.
const WELL: Color32 = Color32::from_rgb(16, 17, 19);
/// A button at rest.
const CONTROL: Color32 = Color32::from_rgb(48, 50, 55);
/// A button under the pointer.
const CONTROL_HOT: Color32 = Color32::from_rgb(62, 65, 71);
/// Whatever is selected or switched on.
const ACCENT: Color32 = Color32::from_rgb(214, 148, 40);
/// The accent behind text, dark enough for the text to stay readable.
const ACCENT_FILL: Color32 = Color32::from_rgb(104, 72, 22);
/// Ordinary text.
const TEXT: Color32 = Color32::from_rgb(214, 216, 220);
/// Labels beside controls, and anything secondary.
const TEXT_DIM: Color32 = Color32::from_rgb(150, 154, 161);
/// Lines between things.
const LINE: Color32 = Color32::from_rgb(52, 54, 59);

/// Set the editor's look on `ctx`.
pub(crate) fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(16.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(7.0, 5.0);
    style.spacing.button_padding = egui::vec2(7.0, 2.0);
    style.spacing.interact_size.y = 22.0;
    style.spacing.indent = 14.0;
    style.spacing.menu_margin = egui::Margin::same(6.0);

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = PANEL;
    v.window_fill = RAISED;
    v.extreme_bg_color = WELL;
    v.faint_bg_color = Color32::from_rgb(32, 33, 37);
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_rounding = Rounding::same(4.0);
    v.menu_rounding = Rounding::same(3.0);
    v.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = v.window_shadow;
    v.selection.bg_fill = ACCENT_FILL;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(244, 226, 190));
    v.hyperlink_color = ACCENT;
    v.override_text_color = None;

    let rounding = Rounding::same(2.0);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_DIM);
    v.widgets.noninteractive.rounding = rounding;
    for (state, fill, text) in [
        (&mut v.widgets.inactive, CONTROL, TEXT),
        (&mut v.widgets.hovered, CONTROL_HOT, Color32::WHITE),
        (&mut v.widgets.active, CONTROL_HOT, Color32::WHITE),
        (&mut v.widgets.open, CONTROL_HOT, Color32::WHITE),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.0_f32, text);
        state.rounding = rounding;
        state.expansion = 0.0;
    }
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(96, 100, 108));
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_style(style);
}
