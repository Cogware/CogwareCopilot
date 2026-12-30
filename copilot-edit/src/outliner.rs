// SPDX-License-Identifier: GPL-3.0-only
//! The widget tree, and the pane that edits whichever widget is selected.
//!
//! Two panes on opposite sides of the preview: the tree on the left says
//! what is there, and the properties on the right say what the selected one
//! is made of.

use copilot::widget::{NodeId, ROOT, Tree};

use crate::menu::{self, Command};
use crate::select::toggle_in;
use crate::{App, describe_node};

mod bands;
mod depth_rows;
pub(crate) mod extras;
mod fields;
#[cfg(test)]
mod interaction_tests;
mod layout_rows;
mod print_rows;
mod properties;
mod ruler_rows;
mod scene_rows;
mod section;
mod shine_rows;
pub(crate) mod typeface;
mod typeface_rows;

/// Where a dragged row is about to land, relative to the row under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Drop {
    /// Just above it, as a sibling.
    Before(NodeId),
    /// Just below it, as a sibling.
    After(NodeId),
    /// Inside it, as its last child.
    Into(NodeId),
}

/// The colour of the marker showing where a drop will land.
const DROP_MARK: egui::Color32 = egui::Color32::from_rgb(80, 200, 255);

impl App {
    /// The widget tree.
    pub(crate) fn outliner(&mut self, ctx: &egui::Context) {
        // Starts each frame empty. A row fills it in when the pointer is over
        // it, and the preview overrides it when the pointer is there instead,
        // so whichever the hand is over is the one outlined.
        self.hover = None;
        let mut cmd = None;
        let mut dropped: Option<(NodeId, Drop)> = None;
        egui::SidePanel::left("outline")
            .default_width(260.0)
            .resizable(true)
            .show(ctx, |ui| {
                // Held, not hidden: the tree is still worth reading while a
                // curve is being shaped, just not worth clicking.
                if self.curve.is_some() || self.document_blocked() {
                    ui.disable();
                }
                ui.strong("Widgets");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let Some(tree) = &self.preview.tree else {
                        ui.weak("The scene has an error.");
                        return;
                    };
                    let mut rows = Rows {
                        selected: &mut self.selected,
                        extra: &mut self.extra,
                        hover: &mut self.hover,
                        reveal: &mut self.reveal,
                        shift: ui.input(|i| i.modifiers.shift || i.modifiers.command),
                        cmd: &mut cmd,
                        dropped: &mut dropped,
                    };
                    for child in tree
                        .get(ROOT)
                        .map(|n| n.children.clone())
                        .unwrap_or_default()
                    {
                        rows.show(ui, tree, child);
                    }
                });
            });
        if self.document_blocked() {
            return;
        }
        if let Some(c) = cmd {
            self.run(c);
        }
        if let Some((dragged, target)) = dropped {
            self.drop_node(dragged, target);
        }
    }

    /// Put `dragged` where a drop on `target` asked for.
    fn drop_node(&mut self, dragged: NodeId, target: Drop) {
        let Some(tree) = self.preview.tree.as_ref() else {
            return;
        };
        let slot = match target {
            Drop::Into(t) => Some((t, tree.get(t).map_or(0, |n| n.children.len()))),
            Drop::Before(t) => tree
                .get(t)
                .and_then(|n| Some((n.parent?, tree.index_in_parent(t)?))),
            Drop::After(t) => tree
                .get(t)
                .and_then(|n| Some((n.parent?, tree.index_in_parent(t)? + 1))),
        };
        // A slot beside the document root is in the tree's own frame, which
        // the file has no words for.
        let Some((into, at)) = slot.filter(|(into, _)| *into != ROOT) else {
            self.status = "Nothing can sit beside the document root".into();
            return;
        };
        if self.move_node(dragged, into, at) {
            self.status = format!("Moved {}", self.describe(dragged));
        }
    }
}

/// What drawing a row needs to reach, gathered so the recursion has one
/// thing to pass on rather than six.
struct Rows<'a> {
    selected: &'a mut Option<NodeId>,
    extra: &'a mut Vec<NodeId>,
    hover: &'a mut Option<NodeId>,
    reveal: &'a mut bool,
    shift: bool,
    cmd: &'a mut Option<Command>,
    dropped: &'a mut Option<(NodeId, Drop)>,
}

impl Rows<'_> {
    /// One row of the outliner, and its subtree.
    fn show(&mut self, ui: &mut egui::Ui, tree: &Tree, id: NodeId) {
        let Some(node) = tree.get(id) else { return };
        let label = describe_node(node);
        let text = if node.visible {
            egui::RichText::new(label.as_str())
        } else {
            egui::RichText::new(format!("{label}  (hidden)")).weak()
        };
        let primary = *self.selected == Some(id);
        let picked = primary || self.extra.contains(&id);

        // A parent's header is a selectable label of its own rather than the
        // collapsing header's text, so that a selected panel is highlighted
        // the way a selected leaf is.
        let movable = node.parent != Some(ROOT);
        let row = |ui: &mut egui::Ui| {
            let r = draggable_row(ui, picked, text.clone());
            // The document root is not offered a payload, having nowhere to
            // go; it still takes clicks like any other row.
            if movable {
                r.dnd_set_drag_payload(id);
                // The only sign a row is travelling: the grab cursor is
                // suppressed for anything that also takes clicks.
                if r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            }
            r
        };
        let r = if node.children.is_empty() {
            row(ui)
        } else {
            egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                ui.id().with(id.0),
                true,
            )
            .show_header(ui, row)
            .body(|ui| {
                for child in &node.children {
                    self.show(ui, tree, *child);
                }
            })
            .1
            .inner
        };
        self.drop_target(ui, &r, id);

        if r.hovered() {
            *self.hover = Some(id);
        }
        if r.clicked() && self.shift {
            toggle_in(self.selected, self.extra, id);
        } else if r.clicked() || (r.secondary_clicked() && !picked) {
            *self.selected = Some(id);
            self.extra.clear();
            // So the text pane scrolls to it as well.
            *self.reveal = true;
        }
        if primary && *self.reveal {
            r.scroll_to_me(None);
        }
        let about = match 1 + self.extra.len() {
            n if n > 1 && picked => format!("{n} selected"),
            _ => label.clone(),
        };
        r.context_menu(|ui| {
            if let Some(c) = menu::context_menu(ui, Some(about.as_str()), !self.extra.is_empty()) {
                *self.cmd = Some(c);
            }
        });
    }

    /// Let a dragged row land on this one, and mark where it would.
    ///
    /// The top and bottom quarters of the row mean beside it on that side;
    /// the middle means inside it.
    fn drop_target(&mut self, ui: &egui::Ui, r: &egui::Response, id: NodeId) {
        let Some(carried) = r.dnd_hover_payload::<NodeId>() else {
            return;
        };
        if *carried == id {
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let rect = r.rect;
        let quarter = rect.height() / 4.0;
        let target = if pos.y < rect.top() + quarter {
            Drop::Before(id)
        } else if pos.y > rect.bottom() - quarter {
            Drop::After(id)
        } else {
            Drop::Into(id)
        };
        let paint = ui.painter();
        let stroke = egui::Stroke::new(2.0_f32, DROP_MARK);
        match target {
            Drop::Before(_) => paint.hline(rect.x_range(), rect.top(), stroke),
            Drop::After(_) => paint.hline(rect.x_range(), rect.bottom(), stroke),
            Drop::Into(_) => paint.rect_stroke(rect, 2.0_f32, stroke),
        };
        if let Some(dragged) = r.dnd_release_payload::<NodeId>() {
            *self.dropped = Some((*dragged, target));
        }
    }
}

/// A selectable row that senses drags as well as clicks: the body of
/// `egui::SelectableLabel` with its sense widened to `click_and_drag`.
///
/// One widget sensing both, because egui discards a click that lands on a
/// drag-only overlay (`egui::hit_test`), and an overlay sensing both would
/// stop the label under it lighting up on hover.
fn draggable_row(ui: &mut egui::Ui, selected: bool, text: egui::RichText) -> egui::Response {
    use egui::{NumExt as _, TextStyle, WidgetInfo, WidgetText, WidgetType};

    let padding = ui.spacing().button_padding;
    let extra = padding + padding;
    let wrap = ui.available_width() - extra.x;
    let galley = WidgetText::from(text).into_galley(ui, None, wrap, TextStyle::Button);

    let mut size = extra + galley.size();
    size.y = size.y.at_least(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_at_least(size, egui::Sense::click_and_drag());
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            galley.text(),
        )
    });

    if ui.is_rect_visible(response.rect) {
        let pos = ui
            .layout()
            .align_size_within_rect(galley.size(), rect.shrink2(padding))
            .min;
        let visuals = ui.style().interact_selectable(&response, selected);
        if selected || response.hovered() || response.highlighted() || response.has_focus() {
            let rect = rect.expand(visuals.expansion);
            ui.painter().rect(
                rect,
                visuals.rounding,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
            );
        }
        ui.painter().galley(pos, galley, visuals.text_color());
    }
    response
}
