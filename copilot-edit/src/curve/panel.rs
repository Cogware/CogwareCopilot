// SPDX-License-Identifier: GPL-3.0-only
//! The side pane while a curve is being shaped: the picked point by its
//! numbers, the cut at its corner, and what can be done to the whole shape.

use copilot::widget::outline::Corner;

use super::Shape;
use super::sketch::{self, Point};
use super::{dims, pieces, tools};
use crate::App;
use crate::canvas::{Gesture, committed, gesture};

/// What the pane asked for, applied once the pane has been drawn.
enum Ask {
    /// Put point `0` at `1`.
    Move(usize, Point, Option<Gesture>),
    /// Cut corner `0` this way.
    Cut(usize, Corner, Option<Gesture>),
    /// Cut every corner this way.
    CutAll(Corner),
    /// Change the radius corners take when they say nothing of their own.
    Radius(u32, Option<Gesture>),
    /// Copy the left half onto the right, or with `true` the top onto the
    /// bottom.
    Mirror(bool),
    /// Take out the points that change nothing.
    Tidy,
    /// Bring the selected points level with point `0`, or with `true` in
    /// line above and below it.
    Align(usize, bool),
    /// Cut the notch into the edge starting at point `0`.
    Notch(usize),
    /// Replace the outline with one of the starting shapes.
    Start(&'static [Point]),
}

/// The names of the three cuts, in the order the pane offers them.
const CUTS: [&str; 3] = ["Sharp", "Fillet", "Chamfer"];

impl App {
    /// The pane that stands in for Properties until Done.
    pub(crate) fn curve_pane(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.curve.as_ref() else { return };
        let (node, shape, picked) = (c.node, c.shape, c.picked);
        let (chosen, mut notch) = (c.chosen(), c.notch);
        let Some(tree) = self.preview.tree.as_ref() else {
            return;
        };
        let Some(size) = tree.get(node).map(|n| n.rect.size) else {
            return;
        };
        // Corners are cut only where the shape is one outline.
        let single = self.curve_pieces().is_none();
        let radius = tree
            .get(node)
            .and_then(|n| Shape::radius(&n.kind))
            .filter(|_| single);
        let piece = c.piece;
        let change = tree
            .get(node)
            .and_then(|n| pieces::rows(ui, &n.kind, piece));
        let pts = self.curve_handles();
        let corners = self.curve_corners();
        // The last pixel of the box is at its size less one, which is where
        // a point at 1.0 is drawn.
        let span = ((size.w.max(2) - 1) as f32, (size.h.max(2) - 1) as f32);
        let mut ask = None;

        ui.strong(match (shape, corners.is_some()) {
            (Shape::Points, true) => "Outline",
            (Shape::Points, false) => "Path",
            (Shape::Envelope { .. }, _) => "Profile",
            (Shape::Series, _) => "Values",
        });
        ui.separator();
        match picked.and_then(|i| pts.get(i).map(|p| (i, *p))) {
            Some((i, (x, y))) => {
                egui::Grid::new("curve-point")
                    .num_columns(2)
                    .min_col_width(90.0)
                    .spacing([8.0, 5.0])
                    .show(ui, |ui| {
                        ui.label("Point");
                        ui.label(if chosen.len() > 1 {
                            format!("{} of {}, {} selected", i + 1, pts.len(), chosen.len())
                        } else {
                            format!("{} of {}", i + 1, pts.len())
                        });
                        ui.end_row();
                        if chosen.len() > 1
                            && let Some(upright) = dims::align_row(ui)
                        {
                            ask = Some(Ask::Align(i, upright));
                        }
                        if shape == Shape::Points {
                            ui.label("Position");
                            ui.horizontal(|ui| {
                                let (mut px, mut py) = ((x * span.0).round(), (y * span.1).round());
                                ui.label("X");
                                let rx = ui.add(
                                    egui::DragValue::new(&mut px)
                                        .range(0.0..=span.0)
                                        .max_decimals(0),
                                );
                                ui.label("Y");
                                let ry = ui.add(
                                    egui::DragValue::new(&mut py)
                                        .range(0.0..=span.1)
                                        .max_decimals(0),
                                );
                                for r in [rx, ry] {
                                    if committed(&r) {
                                        let at = (px / span.0, py / span.1);
                                        ask = Some(Ask::Move(i, at, gesture(&r)));
                                    }
                                }
                            })
                            .response
                            .on_hover_text("Pixels from the top-left of the widget's box.");
                            ui.end_row();
                            if pts.len() > 1 && (corners.is_some() || i > 0) {
                                let before = pts[(i + pts.len() - 1) % pts.len()];
                                if let Some((at, g)) = dims::edge_rows(ui, before, (x, y), span) {
                                    ask = Some(Ask::Move(i, at, g));
                                }
                            }
                        } else {
                            ui.label("Value");
                            let v = if matches!(shape, Shape::Envelope { vertical: true }) {
                                x
                            } else {
                                1.0 - y
                            };
                            ui.label(format!("{:.0}%", v * 100.0));
                            ui.end_row();
                        }
                        if let Some(now) = corners
                            .as_ref()
                            .filter(|_| single)
                            .and_then(|c| c.get(i).copied())
                        {
                            ui.label("Corner");
                            ui.horizontal(|ui| {
                                let (kind, mut amount) = match now {
                                    Corner::Sharp => (0, radius.unwrap_or(0).max(8)),
                                    Corner::Fillet(r) => (1, r),
                                    Corner::Chamfer(d) => (2, d),
                                };
                                let mut pick = kind;
                                egui::ComboBox::from_id_salt("corner-cut")
                                    .selected_text(CUTS[kind])
                                    .show_ui(ui, |ui| {
                                        for (index, title) in CUTS.iter().enumerate() {
                                            ui.selectable_value(&mut pick, index, *title);
                                        }
                                    });
                                let make = |kind: usize, amount: u32| match kind {
                                    1 => Corner::Fillet(amount.max(1)),
                                    2 => Corner::Chamfer(amount.max(1)),
                                    _ => Corner::Sharp,
                                };
                                if pick != kind {
                                    ask = Some(Ask::Cut(i, make(pick, amount), None));
                                }
                                if kind != 0 {
                                    let r = ui.add(
                                        egui::DragValue::new(&mut amount)
                                            .range(1..=4096)
                                            .suffix(" px"),
                                    );
                                    if committed(&r) {
                                        ask = Some(Ask::Cut(i, make(kind, amount), gesture(&r)));
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("");
                            if ui.button("Apply to all corners").clicked() {
                                ask = Some(Ask::CutAll(now));
                            }
                            ui.end_row();
                        }
                    });
            }
            None => {
                ui.weak(if single {
                    "Select a point to set its position and corner."
                } else {
                    "Select a point to set its position. Click another piece to shape it."
                });
            }
        }

        if corners.is_some() {
            ui.add_space(8.0);
            ui.strong("Shape");
            ui.separator();
            egui::Grid::new("curve-shape")
                .num_columns(2)
                .min_col_width(90.0)
                .spacing([8.0, 5.0])
                .show(ui, |ui| {
                    if let Some(mut r) = radius {
                        ui.label("Corner radius")
                            .on_hover_text("For every corner without a cut of its own.");
                        let response =
                            ui.add(egui::DragValue::new(&mut r).range(0..=4096).suffix(" px"));
                        if committed(&response) {
                            ask = Some(Ask::Radius(r, gesture(&response)));
                        }
                        ui.end_row();
                    }
                    ui.label("Mirror");
                    ui.horizontal(|ui| {
                        if ui.button("Left onto right").clicked() {
                            ask = Some(Ask::Mirror(false));
                        }
                        if ui.button("Top onto bottom").clicked() {
                            ask = Some(Ask::Mirror(true));
                        }
                    });
                    ui.end_row();
                    ui.label("Start from");
                    ui.menu_button("Choose…", |ui| {
                        for (title, points) in sketch::STARTS {
                            if ui.button(*title).clicked() {
                                ask = Some(Ask::Start(points));
                                ui.close_menu();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    if ui
                        .button("Remove redundant points")
                        .on_hover_text("Points on a straight run between their neighbours.")
                        .clicked()
                    {
                        ask = Some(Ask::Tidy);
                    }
                    ui.end_row();
                    if dims::notch_rows(ui, &mut notch, picked.is_some())
                        && let Some(edge) = picked
                    {
                        // An edge taken by both ends starts at whichever of
                        // the two comes first round the shape.
                        let n = pts.len().max(1);
                        let before = (edge + n - 1) % n;
                        let from = if chosen.len() == 2 && chosen.contains(&before) {
                            before
                        } else {
                            edge
                        };
                        ask = Some(Ask::Notch(from));
                    }
                });
        }

        ui.add_space(10.0);
        for line in [
            "Drag a hollow handle to add a point, or an edge to move it.",
            "Shift-click selects several points to move or align.",
            "Points snap to the box, its centre lines and each other.",
            "Shift holds a drag level or upright. Ctrl ignores snapping.",
            "Arrows move the selected point 1 px, 10 with Shift.",
        ] {
            if shape == Shape::Points {
                ui.weak(line);
            }
        }

        if let Some(c) = self.curve.as_mut() {
            c.notch = notch;
        }
        if let Some(change) = change {
            return self.change_pieces(change);
        }
        let Some(ask) = ask else { return };
        let mut pts = pts;
        let mut cut = corners;
        let usual = self.usual_corner();
        let structural = matches!(
            ask,
            Ask::Mirror(_) | Ask::Tidy | Ask::Start(_) | Ask::Notch(_)
        );
        let mut g = None;
        match ask {
            Ask::Move(i, at, gesture) => {
                pts[i] = (at.0.clamp(0.0, 1.0), at.1.clamp(0.0, 1.0));
                g = gesture;
            }
            Ask::Cut(i, corner, gesture) => {
                if let Some(cut) = cut.as_mut() {
                    cut[i] = corner;
                }
                g = gesture;
            }
            Ask::Radius(r, gesture) => {
                // Corners that took the old radius take the new one: they
                // are written as plain points either way.
                let fields = [("radius", Some(r.to_string()))];
                self.curve_fields(node, gesture, &fields);
                return;
            }
            Ask::CutAll(Corner::Chamfer(d)) => {
                if let Some(cut) = cut.as_mut() {
                    cut.fill(Corner::Chamfer(d));
                }
            }
            Ask::CutAll(corner) => {
                // One fillet all round is what the radius is, and no corner
                // then needs to say anything.
                let r = match corner {
                    Corner::Fillet(r) => r,
                    _ => 0,
                };
                let text = sketch::outline_text(&pts, &[], Corner::Sharp);
                let fields = [("radius", Some(r.to_string())), ("points", Some(text))];
                self.curve_fields(node, None, &fields);
                return;
            }
            Ask::Mirror(top) => {
                let (p, c) = sketch::mirrored(&pts, cut.as_deref().unwrap_or(&[]), top);
                (pts, cut) = (p, Some(c));
            }
            Ask::Tidy => {
                let (p, c) = sketch::without_redundant(&pts, cut.as_deref().unwrap_or(&[]), span);
                (pts, cut) = (p, Some(c));
            }
            Ask::Align(to, upright) => pts = tools::aligned(&pts, &chosen, to, upright),
            Ask::Notch(edge) => {
                let cuts = cut.as_deref().unwrap_or(&[]);
                match tools::notched(&pts, cuts, edge, notch, span, usual) {
                    Some((p, c)) => (pts, cut) = (p, Some(c)),
                    None => {
                        self.status = "The notch does not fit that edge.".into();
                        return;
                    }
                }
            }
            Ask::Start(points) => {
                pts = points.to_vec();
                cut = Some(vec![usual; pts.len()]);
            }
        }
        if structural && let Some(c) = self.curve.as_mut() {
            c.pick(None);
            c.drag = None;
        }
        self.write_curve(&pts, cut.as_deref(), g);
    }

    /// Write whole fields of the widget being shaped, as one of the mode's
    /// own edits.
    fn curve_fields(
        &mut self,
        node: copilot::widget::NodeId,
        g: Option<Gesture>,
        fields: &[(&str, Option<String>)],
    ) {
        if let Some(c) = self.curve.as_mut() {
            c.redo_steps = 0;
        }
        self.reserve_curve_history();
        self.set_fields_of(node, g, fields);
    }
}
