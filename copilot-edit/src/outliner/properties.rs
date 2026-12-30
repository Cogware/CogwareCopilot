// SPDX-License-Identifier: GPL-3.0-only
//! The properties pane: the selected widget's fields, or the scene's own when nothing is selected.

use copilot::widget::NodeId;

use crate::bind_ui::{self, BindEdit};
use crate::canvas::{Gesture, committed, gesture};
use crate::touch_ui::TouchEdit;
use crate::{App, inspect, kind_name};

use super::ruler_rows::{self, RulerEdit};
use super::section::section;
use super::{depth_rows, extras, fields, layout_rows, print_rows, shine_rows, typeface_rows};

impl App {
    /// The selected widget's properties: its rect, its name, and the fields
    /// its kind has.
    pub(crate) fn properties_pane(&mut self, ui: &mut egui::Ui) {
        crate::inspect::palette::publish(ui.ctx(), &self.text);
        if let Some(error) = &self.preview.error {
            ui.colored_label(ui.visuals().error_fg_color, "Source error");
            ui.label(error);
        }
        // Scrolled both ways: a grid row or a long field name that does not
        // fit scrolls here, rather than pushing the whole side pane wider
        // and eating the canvas.
        egui::ScrollArea::both().show(ui, |ui| {
            ui.push_id(self.properties_scope(), |ui| {
                ui.add_enabled_ui(
                    self.preview.error.is_none() && !self.document_blocked(),
                    |ui| self.selected_properties(ui),
                );
            });
        });
    }

    /// The id the pane's widgets are scoped under, so state a control keeps
    /// between frames does not carry over to another widget or document.
    pub(crate) fn properties_scope(&self) -> egui::Id {
        egui::Id::new((
            "widget-properties",
            self.document_epoch,
            &self.path,
            self.selected.map(|id| id.0),
        ))
    }

    /// The primary widget's sections, applying at most one edit a frame.
    fn selected_properties(&mut self, ui: &mut egui::Ui) {
        let Some((id, mut node)) = self
            .selected
            .and_then(|id| Some((id, self.preview.tree.as_ref()?.get(id)?.clone())))
        else {
            self.scene_pane(ui);
            return;
        };
        // Print that is out holds its unlit colour; the rows show the one
        // the file calls its colour whichever is on the canvas.
        let lit = self.preview.tree.as_ref().and_then(|t| t.lit(id));
        if let Some(shown) = lit.and_then(|l| node.kind.with_ink(l.ink(true))) {
            node.kind = shown;
        }
        let (kind, paired) = (&node.kind, lit.is_some());
        // At most one edit per frame, because each is spliced into the text
        // and the text is reparsed: two in the same frame would have the
        // second computing its span against a document the first had moved.
        // The gesture comes along so a dragged box is one undo step however
        // long it is dragged.
        let mut edit: Option<(&'static str, String, Option<Gesture>)> = None;
        ui.horizontal(|ui| {
            // Editable, because a name is not decoration: it is how a touch
            // action, a pager and the preview values find a widget.
            let mut name = node.name.clone().unwrap_or_default();
            let r = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text("Name")
                    .desired_width(180.0),
            );
            if committed(&r) {
                edit = Some(("name", inspect::Value::Text(name).to_scene(), gesture(&r)));
            }
            ui.weak(crate::starter::widget_title(kind_name(kind)));
        });
        let others = self.extra.len();
        if others > 0 {
            ui.weak(format!(
                "{} selected. Content, appearance and shape apply to all of this type.",
                others + 1
            ));
        }
        let shadow = self.preview.tree.as_ref().and_then(|t| t.shadow(id));
        // Looked up before the rows are drawn, because a bound reading is
        // typed in the units of its binding rather than as a bare fraction.
        let bound: Vec<&copilot::scene::Binding> = self
            .preview
            .bindings
            .iter()
            .filter(|b| b.node == id)
            .collect();
        let mut note = |e: Option<(&'static str, String, Option<Gesture>)>| {
            if edit.is_none() {
                edit = e;
            }
        };
        let mut font_edit = None;
        let mut face_ask = None;
        let face_error = typeface_rows::error_id(self.properties_scope());
        let mut remove_field = None;
        let mut bind_edit = None;
        let mut zone_edit = None;
        let mut shape_curve = None;
        let mut touch_edit = None;
        let mut ruler_edit = None;
        let mut source_edit = None;

        let asset = self.asset_note(kind);
        if fields::has(kind, "Content") || asset.is_some() {
            section(ui, "Content", true, |ui| {
                note(fields::rows(ui, kind, &bound, "Content", paired));
                if let copilot::widget::Kind::Label { font, .. } = kind {
                    font_edit = extras::font_row(ui, *font, &self.preview.font_files);
                    // Looked up once for each font the label is given: it
                    // reads the scene's folder, which a frame should not.
                    let files = &self.preview.font_files;
                    let key = ui
                        .id()
                        .with(("typeface", copilot::font::name_of(*font, files)));
                    let shown = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| {
                        let shown = self.typeface_shown(*font);
                        ui.data_mut(|d| d.insert_temp(key, shown.clone()));
                        shown
                    });
                    let error = ui.data(|d| d.get_temp::<String>(face_error));
                    face_ask = typeface_rows::rows(ui, &shown, error.as_deref());
                }
                if let copilot::widget::Kind::Led { print, .. } = kind
                    && !print.legend.is_empty()
                {
                    font_edit = extras::font_row(ui, print.font, &self.preview.font_files);
                }
                if let copilot::widget::Kind::Ruler(ruler) = kind {
                    let own = self.preview.tree.as_ref().and_then(|t| t.absolute_rect(id));
                    let (bars, fonts) = (self.named_bars(), &self.preview.font_files);
                    ruler_edit = ruler_rows::rows(
                        ui,
                        ruler,
                        &bars,
                        fonts,
                        node.rect,
                        own.unwrap_or(node.rect),
                    );
                }
                if let copilot::widget::Kind::Reflection(look) = kind
                    && let Some(tree) = self.preview.tree.as_ref()
                {
                    source_edit = shine_rows::row(ui, look, tree);
                }
                if let Some((text, missing)) = &asset {
                    if *missing {
                        ui.colored_label(ui.visuals().error_fg_color, text);
                    } else {
                        ui.weak(text);
                    }
                }
            });
        }
        // Straight after what the widget says: where it sits and how big it
        // is are changed far more often than how it is drawn.
        let mut centre = None;
        let past = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.absolute_rect(id))
            .and_then(|abs| crate::arrange::overhang(abs, self.preview.scene_size()));
        section(ui, "Layout", true, |ui| {
            let hold = self.preview.tree.as_ref().map(|t| t.hold(id));
            let turn = self.preview.tree.as_ref().map(|t| t.turn(id));
            note(layout_rows::rows(
                ui,
                &node,
                hold.unwrap_or_default(),
                turn.unwrap_or_default(),
                &mut centre,
            ));
            if let Some(past) = &past {
                ui.colored_label(ui.visuals().warn_fg_color, past);
            }
        });
        // A binding is per widget, not per kind -- two bars can show two
        // gauges -- so it has its own rows and goes to the primary only.
        if kind.bind_target().is_some() || paired || !bound.is_empty() {
            section(ui, "Data", true, |ui| {
                egui::Grid::new("props-bind")
                    .min_col_width(super::section::LABELS)
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        bind_edit = bind_ui::bind_rows(ui, kind, &bound, paired)
                    });
            });
        }
        let zones = crate::zones_ui::zones_of(kind);
        if fields::has(kind, "Appearance") || zones.is_some() || kind.ink().is_some() {
            section(ui, "Appearance", true, |ui| {
                note(fields::rows(ui, kind, &bound, "Appearance", paired));
                note(print_rows::rows(ui, kind, lit));
                for (field, label) in extras::removals(kind) {
                    if ui.small_button(label).clicked() {
                        remove_field = Some(field);
                    }
                }
                // A gauge's bands are a list, so they get rows of their own
                // below the one-row-per-field grid, beside the colours they
                // replace.
                if let Some(zones) = zones {
                    ui.add_space(4.0);
                    ui.label("Colour bands");
                    zone_edit = crate::zones_ui::zone_rows(
                        ui,
                        zones,
                        crate::zones_ui::fill_of(kind),
                        crate::zones_ui::has_cursor(kind),
                        crate::zones_ui::has_cells(kind),
                        extras::scale_of("value", &bound),
                    );
                }
            });
        }
        // A curve is a row of numbers, and the place to shape one is on the
        // widget rather than in a column of drag boxes or the text pane.
        let curve = crate::curve::Shape::of(kind);
        if fields::has(kind, "Shape") || curve.is_some() {
            section(ui, "Shape", true, |ui| {
                note(fields::rows(ui, kind, &bound, "Shape", paired));
                // A closed piece has an outline; a line and a path bar have
                // points along them.
                let closed = crate::curve::outline_of(kind).is_some()
                    || matches!(kind, copilot::widget::Kind::Panel { .. });
                let verb = |shape: crate::curve::Shape| {
                    if closed {
                        "Edit outline…"
                    } else {
                        shape.verb()
                    }
                };
                if let Some((shape, field)) = curve
                    && ui.button(verb(shape)).clicked()
                {
                    shape_curve = Some((shape, field));
                }
                // A bank's two long sides are lines of their own, shaped the
                // way any line is.
                if matches!(kind, copilot::widget::Kind::SegBar { .. }) {
                    ui.horizontal(|ui| {
                        for (label, field, hint) in crate::curve::EDGES {
                            if ui.button(label).on_hover_text(hint).clicked() {
                                shape_curve = Some((crate::curve::Shape::Points, field));
                            }
                        }
                    });
                }
            });
        }
        if fields::has(kind, "Thresholds") {
            section(ui, "Thresholds", true, |ui| {
                note(fields::rows(ui, kind, &bound, "Thresholds", paired));
            });
        }
        let depth = self
            .preview
            .tree
            .as_ref()
            .map_or(copilot::widget::shadow::Depth::NONE, |t| t.depth(id));
        // Open once any of it is in use, so what is set is never hidden.
        let lit = shadow.is_some() || depth != copilot::widget::shadow::Depth::NONE;
        // A reflection is light already, and gives off and stops none.
        if !matches!(kind, copilot::widget::Kind::Reflection(_)) {
            section(ui, "Light and depth", lit, |ui| {
                note(depth_rows::rows(ui, shadow, depth));
            });
        }
        // Folded until wanted: a widget is far more often something that
        // shows a reading than something that is pressed.
        let pressed = self
            .preview
            .hotspots
            .iter()
            .find(|h| h.node == id)
            .map(|h| h.action.clone());
        section(ui, "Touch", pressed.is_some(), |ui| {
            egui::Grid::new("props-touch")
                .min_col_width(super::section::LABELS)
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    touch_edit = crate::touch_ui::touch_rows(ui, pressed.as_ref());
                });
        });

        if self.document_blocked() {
            return;
        }
        if let Some(how) = centre {
            self.arrange(how);
            return;
        }
        if let Some(field) = remove_field {
            self.unset_field_of(id, field);
            return;
        }
        if let Some(ask) = face_ask {
            match self.answer_typeface(ask) {
                Some(Err(e)) => ui.data_mut(|d| d.insert_temp(face_error, e.to_string())),
                Some(Ok(())) => ui.data_mut(|d| d.remove::<String>(face_error)),
                None => {}
            }
            return;
        }
        match font_edit {
            Some(Some(name)) => return self.set_field_of(id, None, "font", &name),
            Some(None) => return self.unset_field_of(id, "font"),
            None => {}
        }
        match source_edit {
            Some(Some(name)) => return self.set_field_of(id, None, "of", &name),
            Some(None) => return self.unset_field_of(id, "of"),
            None => {}
        }
        if let Some((z, g)) = zone_edit {
            self.set_colour_bands(id, g, z);
            return;
        }
        if let Some((shape, field)) = shape_curve {
            self.start_curve(id, shape, field);
            return;
        }
        match ruler_edit {
            Some(RulerEdit::Set(field, value, g)) => {
                return self.set_field_of(id, g, field, &value);
            }
            Some(RulerEdit::Unset(field)) => return self.unset_field_of(id, field),
            // Both under one gesture, so one undo takes the ruler back off
            // the bar and back to its old box.
            Some(RulerEdit::Follow(name, r)) => {
                let rect = format!("[{}, {}, {}, {}]", r.left(), r.top(), r.size.w, r.size.h);
                let step = |ends| {
                    Some(Gesture {
                        id: egui::Id::new("ruler follows"),
                        ends,
                    })
                };
                self.set_field_of(id, step(false), "rect", &rect);
                let name = inspect::Value::Text(name).to_scene();
                return self.set_field_of(id, step(true), "follows", &name);
            }
            None => {}
        }
        if let Some((b, g)) = bind_edit {
            match b {
                BindEdit::Set(v) => self.set_field_of(id, g, "bind", &v),
                BindEdit::Unset => self.unset_field_of(id, "bind"),
            }
            return;
        }
        if let Some(t) = touch_edit {
            match t {
                TouchEdit::Set(v) => self.set_field_of(id, None, "touch", &v),
                TouchEdit::Unset => self.unset_field_of(id, "touch"),
            }
            return;
        }
        if let Some((field, value, g)) = edit {
            if field == "antialias" {
                match value.as_str() {
                    "inherit" => self.unset_field_of(id, "antialias"),
                    on => self.set_field_of(id, None, "antialias", &(on == "on").to_string()),
                }
                return;
            }
            // Not a field of the file: the background lights when the symbol
            // has a colour of its own, and the symbol when it has none.
            if field == "lit_part" {
                match value.as_str() {
                    "\"background\"" => {
                        self.set_field_of(id, None, "mask", crate::inspect::lamp::PRINTED);
                    }
                    _ => self.unset_field_of(id, "mask"),
                }
                return;
            }
            // Any widget can lean, turn, glow or cast a shadow, so the whole
            // selection takes those.
            if matches!(field, "lean" | "rotate") || depth_rows::FIELDS.contains(&field) {
                let all = self.members();
                // An empty value is a colour handed back to the widget.
                if value.is_empty() {
                    all.iter().for_each(|&m| self.unset_field_of(m, field));
                } else {
                    self.edit_each(&all, g, field, &value);
                }
                return;
            }
            // A kind's own field goes to every selected widget of that kind:
            // that is what selecting five leds and picking a colour means.
            // The rect and the name are each widget's own.
            let targets: Vec<NodeId> = if field == "rect" || field == "name" {
                vec![id]
            } else {
                let kind = kind_name(&node.kind);
                self.members()
                    .into_iter()
                    .filter(|&m| {
                        self.preview
                            .tree
                            .as_ref()
                            .and_then(|t| t.get(m))
                            .is_some_and(|n| kind_name(&n.kind) == kind)
                    })
                    .collect()
            };
            // An empty value is a field handed back to the widget.
            if value.is_empty() {
                targets.iter().for_each(|&m| self.unset_field_of(m, field));
                return;
            }
            self.edit_each(&targets, g, field, &value);
        }
    }

    /// The bars a ruler could graduate: every named `segbar`, `bar` and
    /// `sweep`, with its box on the display.
    pub(crate) fn named_bars(&self) -> Vec<ruler_rows::Bar> {
        let Some(tree) = self.preview.tree.as_ref() else {
            return Vec::new();
        };
        (1..tree.len() as u32)
            .map(NodeId)
            .filter_map(|id| {
                let node = tree.get(id)?;
                use copilot::widget::Kind;
                let bar = matches!(
                    node.kind,
                    Kind::SegBar { .. } | Kind::Bar { .. } | Kind::Sweep(_)
                );
                Some((node.name.clone().filter(|_| bar)?, tree.absolute_rect(id)?))
            })
            .collect()
    }

    /// What to say about the picture or animation `kind` names, and whether
    /// it is a fault.
    fn asset_note(&self, kind: &copilot::widget::Kind) -> Option<(String, bool)> {
        let (what, key, index, count) = match kind {
            copilot::widget::Kind::Image { image } => {
                ("image", "images", *image, self.preview.images.len())
            }
            copilot::widget::Kind::Anim { anim, .. } => {
                ("animation", "anims", *anim, self.preview.clips.len())
            }
            _ => return None,
        };
        if index as usize >= count {
            return Some((format!("No {what} {index}: the scene lists {count}."), true));
        }
        if let copilot::widget::Kind::Anim { anim, frame, .. } = kind
            && let Some(clip) = self.preview.clips.get(*anim)
            && *frame as usize >= clip.frames.len()
        {
            return Some((
                format!("Frame {frame} is past the last of {}.", clip.frames.len()),
                true,
            ));
        }
        let source = copilot::scene::parse(&self.text).ok()?;
        let path = source.get(key)?.as_array()?.get(index as usize)?.as_str()?;
        Some((path.to_string(), false))
    }
}
