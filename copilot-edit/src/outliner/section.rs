// SPDX-License-Identifier: GPL-3.0-only
//! A titled section of the properties pane that can be folded away.

/// The width of the label column in every section, so the controls line up
/// down the whole pane and not section by section.
pub(super) const LABELS: f32 = 118.0;

/// Draw `body` under `title`, folded or not as it was last left.
///
/// The fold belongs to the title and not to the widget selected, so closing
/// Touch once keeps it closed on everything.
pub(super) fn section<R>(
    ui: &mut egui::Ui,
    title: &str,
    open: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let id = egui::Id::new(("properties-section", title));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open)
        .show_header(ui, |ui| ui.strong(title))
        .body(body)
        .2
        .map(|inner| inner.inner)
}
