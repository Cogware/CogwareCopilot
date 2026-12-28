// SPDX-License-Identifier: GPL-3.0-only
//! Point gestures use screen-sized targets and one history step per drag.

use super::{ACTIVE, Edit, GRAB, HANDLE, Shape, insert_at, sketch, tools};
use crate::{App, canvas::Gesture};

impl App {
    /// Draw the handles over the widget and let the pointer move them.
    ///
    /// `view` is the one the preview was drawn in, so the handles land on
    /// the pixels they belong to however it is zoomed.
    pub(crate) fn curve_overlay(&mut self, ui: &mut egui::Ui, view: &crate::view::View) {
        if self.document_blocked() || !ui.is_enabled() || self.preview.error.is_some() {
            if self
                .curve
                .as_mut()
                .is_some_and(|curve| curve.drag.take().is_some())
            {
                // A dialog can interrupt a held pointer; the next point
                // drag must not continue the interrupted undo gesture.
                self.gesture = None;
            }
            return;
        }
        let Some(c) = self.curve.as_ref() else { return };
        let (node, shape) = (c.node, c.shape);
        let Some(rect) = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.absolute_rect(node))
        else {
            return;
        };
        let pts = self.curve_handles();

        // Where the widget's box lands on screen, and the two conversions
        // between a handle's fraction of it and a point in the panel.
        let (x0, y0) = view.to_screen(copilot::Point {
            x: rect.left(),
            y: rect.top(),
        });
        let (w, h) = (
            rect.size.w as f32 * view.scale,
            rect.size.h as f32 * view.scale,
        );
        let box_ = egui::Rect::from_min_size(egui::pos2(x0, y0), egui::vec2(w, h));
        let to_screen = |p: (f32, f32)| egui::pos2(x0 + p.0 * w, y0 + p.1 * h);
        let to_frac = |p: egui::Pos2| {
            (
                ((p.x - x0) / w.max(1.0)).clamp(0.0, 1.0),
                ((p.y - y0) / h.max(1.0)).clamp(0.0, 1.0),
            )
        };

        // Everything but the widget goes behind a veil: the mode is exclusive
        // and it should look it.
        let painter = ui.painter();
        let veil = egui::Color32::from_black_alpha(150);
        let full = ui.clip_rect();
        for r in [
            egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, box_.min.y)),
            egui::Rect::from_min_max(egui::pos2(full.min.x, box_.max.y), full.max),
            egui::Rect::from_min_max(
                egui::pos2(full.min.x, box_.min.y),
                egui::pos2(box_.min.x, box_.max.y),
            ),
            egui::Rect::from_min_max(
                egui::pos2(box_.max.x, box_.min.y),
                egui::pos2(full.max.x, box_.max.y),
            ),
        ] {
            painter.rect_filled(r, 0.0, veil);
        }
        painter.rect_stroke(box_, 0.0, egui::Stroke::new(1.0_f32, ACTIVE));

        // The curve itself, so a row of handles reads as the shape it is.
        // Cased in black: a thin line over lit cells is otherwise lost.
        let corners = self.curve_corners();
        let closed = corners.is_some();
        // The pieces not being shaped, faint behind the one that is.
        let others: Vec<(usize, Vec<egui::Pos2>, bool)> = self
            .curve_pieces()
            .map(|(pieces, now)| {
                let all = pieces.iter().enumerate().filter(|(i, _)| *i != now);
                all.map(|(i, piece)| {
                    let line = piece.points.iter().map(|p| to_screen(*p)).collect();
                    (i, line, piece.width.is_none())
                })
                .collect()
            })
            .unwrap_or_default();
        for (_, line, closed) in &others {
            let mut line = line.clone();
            if *closed {
                line.extend(line.first().copied());
            }
            let faint = egui::Stroke::new(1.5_f32, HANDLE.gamma_multiply(0.5));
            painter.add(egui::Shape::line(line, faint));
        }
        if pts.len() > 1 {
            let mut line: Vec<egui::Pos2> = pts.iter().map(|p| to_screen(*p)).collect();
            if closed {
                line.push(line[0]);
            }
            painter.add(egui::Shape::line(
                line.clone(),
                egui::Stroke::new(3.0_f32, egui::Color32::from_black_alpha(160)),
            ));
            painter.add(egui::Shape::line(line, egui::Stroke::new(1.5_f32, HANDLE)));
        }
        // The lines the dragged handle is sitting on.
        if let Some((gx, gy)) = self.curve.as_ref().map(|c| c.guides) {
            let stroke = egui::Stroke::new(1.0_f32, ACTIVE);
            if let Some(x) = gx {
                painter.vline(x0 + x * w, box_.y_range(), stroke);
            }
            if let Some(y) = gy {
                painter.hline(box_.x_range(), y0 + y * h, stroke);
            }
        }

        let resp = ui.interact(
            box_.expand(GRAB * 2.0),
            ui.id().with(("curve", node.0)),
            egui::Sense::click_and_drag(),
        );
        let pointer = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
        let nearest = |p: egui::Pos2| {
            pts.iter()
                .enumerate()
                .map(|(i, q)| (i, to_screen(*q).distance(p)))
                .filter(|(_, d)| *d <= GRAB * 2.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        // A free shape grows from the middle of an edge: a hollow handle
        // there, which a click or a drag turns into a point.
        let mids: Vec<(usize, (f32, f32))> = if shape.free_x() && pts.len() > 1 {
            let edges = if closed { pts.len() } else { pts.len() - 1 };
            (0..edges)
                .map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    (i + 1, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
                })
                .collect()
        } else {
            Vec::new()
        };
        let nearest_mid = |p: egui::Pos2| {
            mids.iter()
                .map(|(at, m)| (*at, *m, to_screen(*m).distance(p)))
                .filter(|(.., d)| *d <= GRAB * 1.6)
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(at, m, _)| (at, m))
        };
        let near = pointer.and_then(nearest);
        let near_mid = pointer.filter(|_| near.is_none()).and_then(nearest_mid);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(if near.is_some() {
                match shape {
                    Shape::Points => egui::CursorIcon::Grab,
                    Shape::Envelope { vertical: true } => egui::CursorIcon::ResizeHorizontal,
                    _ => egui::CursorIcon::ResizeVertical,
                }
            } else if near_mid.is_some() {
                egui::CursorIcon::Copy
            } else {
                egui::CursorIcon::Default
            });
        }

        let chosen = self.curve.as_ref().map(|c| c.chosen()).unwrap_or_default();
        for (at, m) in &mids {
            let hot = near_mid.is_some_and(|(i, _)| i == *at);
            let stroke = egui::Stroke::new(1.0_f32, if hot { ACTIVE } else { HANDLE });
            painter.circle_stroke(to_screen(*m), GRAB - 1.5, stroke);
        }
        for (i, p) in pts.iter().enumerate() {
            let at = to_screen(*p);
            let hot = near == Some(i) || chosen.contains(&i);
            painter.circle_filled(at, GRAB, if hot { ACTIVE } else { HANDLE });
        }

        let mut edit: Option<Edit> = None;
        let mut added: Option<(usize, (f32, f32))> = None;
        let primary = egui::PointerButton::Primary;
        // Shift or Ctrl on a click adds to the selection, as it does for
        // widgets; on a drag they keep their sketching meanings.
        let adding = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if resp.drag_started_by(primary) {
            // The pointer may already be past the hit target on the first
            // drag frame; the press is the handle the person took hold of.
            let press = ui.input(|i| i.pointer.press_origin());
            let grabbed = press.and_then(nearest);
            if grabbed.is_none() {
                added = press.and_then(nearest_mid);
            }
            // Neither a point nor a midpoint: an edge, taken by both ends.
            let edge = press
                .filter(|_| grabbed.is_none() && added.is_none() && shape.free_x())
                .and_then(|p| {
                    let line: Vec<(f32, f32)> = pts.iter().map(|q| to_screen(*q).into()).collect();
                    tools::edge_near(&line, closed, p.into(), GRAB * 1.6)
                });
            if let Some(c) = self.curve.as_mut() {
                c.drag = grabbed.or(added.map(|(at, _)| at)).or(edge);
                if let Some(a) = edge {
                    c.pick(Some(a));
                    c.also.push((a + 1) % pts.len());
                } else if !c
                    .drag
                    .is_some_and(|i| chosen.len() > 1 && chosen.contains(&i))
                {
                    c.pick(c.drag);
                }
                c.drag_from = c
                    .drag
                    .and_then(|i| pts.get(i).copied())
                    .or(added.map(|(_, m)| m));
            }
        } else if resp.clicked()
            && near.is_none()
            && near_mid.is_none()
            && let Some(at) = resp.interact_pointer_pos()
            && let Some((other, ..)) = others.iter().find(|(_, line, closed)| {
                let line: Vec<(f32, f32)> = line.iter().map(|p| (*p).into()).collect();
                tools::edge_near(&line, *closed, at.into(), GRAB * 1.6).is_some()
            })
        {
            return self.pick_piece(*other);
        } else if resp.clicked() && near.is_none() {
            added = near_mid;
            if let Some(c) = self.curve.as_mut() {
                c.pick(added.map(|(at, _)| at));
            }
            // A row of cells or samples has no edges to split: a click
            // between two adds one there, in order along the row.
            if !shape.free_x()
                && let Some(p) = resp.interact_pointer_pos().filter(|p| box_.contains(*p))
            {
                let f = to_frac(p);
                added = Some((insert_at(&pts, f, shape), f));
            }
        } else if resp.clicked()
            && let Some(c) = self.curve.as_mut()
        {
            match near {
                Some(i) if adding && shape.free_x() => c.toggle(i),
                _ => c.pick(near),
            }
        }

        let dragging = self.curve.as_ref().and_then(|c| c.drag);
        if let Some((at, point)) = added {
            let mut next = pts.clone();
            next.insert(at.min(next.len()), point);
            if let Some(c) = self.curve.as_mut() {
                c.pick(Some(at));
            }
            // Part of the drag that follows it, when one does, so pulling a
            // new point out of an edge is one step to undo.
            let g = resp.drag_started_by(primary).then_some(Gesture {
                id: resp.id,
                ends: false,
            });
            edit = Some((next, g));
        } else if let (Some(i), Some(p)) = (dragging, resp.interact_pointer_pos())
            && i < pts.len()
            && (resp.dragged_by(primary) || resp.drag_stopped_by(primary))
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let mut next = pts.clone();
            let mut f = to_frac(p);
            let mut guides = (None, None);
            let group: Vec<usize> = self
                .curve
                .as_ref()
                .map(|c| c.chosen())
                .filter(|g| g.len() > 1 && g.contains(&i))
                .unwrap_or_default();
            // Along the curve is the author's only where the curve is a shape.
            next[i] = if shape.free_x() {
                let (shift, free) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
                let from = self.curve.as_ref().and_then(|c| c.drag_from);
                if let (true, Some(from)) = (shift, from) {
                    f = sketch::locked(from, f, (w, h));
                }
                if !free {
                    // The points moving with this one are not lines to
                    // snap to: they keep their distance from it.
                    let still: Vec<(f32, f32)> = pts
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| *k == i || !group.contains(k))
                        .map(|(_, p)| *p)
                        .collect();
                    let me = (0..i).filter(|k| !group.contains(k)).count();
                    (f, guides) = sketch::snap(&still, me, f, (w, h), SNAP);
                    f = self.on_grid(f, guides, rect.size);
                }
                f
            } else if matches!(shape, Shape::Envelope { vertical: true }) {
                (f.0, pts[i].1)
            } else {
                (pts[i].0, f.1)
            };
            if !group.is_empty() {
                let by = (next[i].0 - pts[i].0, next[i].1 - pts[i].1);
                next = tools::shifted(&pts, &group, by);
            }
            if let Some(c) = self.curve.as_mut() {
                c.guides = guides;
            }
            edit = Some((
                next,
                Some(Gesture {
                    id: resp.id,
                    ends: resp.drag_stopped_by(primary),
                }),
            ));
        }

        if ui.ctx().memory(|m| m.focused().is_none()) {
            if ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
            }) {
                self.delete_curve_point();
                return;
            }
            if shape.free_x()
                && let Some(step) = nudge(ui)
                && !chosen.is_empty()
            {
                let by = (
                    step.0 / (rect.size.w.max(2) - 1) as f32,
                    step.1 / (rect.size.h.max(2) - 1) as f32,
                );
                edit = Some((tools::shifted(&pts, &chosen, by), None));
            }
        }
        if let Some((next, g)) = edit
            && next != pts
        {
            let corners = corners.map(|mut corners| {
                if let Some((at, _)) = added {
                    corners.insert(at.min(corners.len()), self.usual_corner());
                }
                corners
            });
            self.write_curve(&next, corners.as_deref(), g);
        }
        if resp.drag_stopped_by(primary) {
            if let Some(c) = self.curve.as_mut() {
                c.drag = None;
                c.drag_from = None;
                c.guides = (None, None);
            }
            self.gesture = None;
        }
    }

    /// `f` moved onto the layout grid, when there is one, on whichever axis
    /// has not already snapped to something better.
    fn on_grid(
        &self,
        f: (f32, f32),
        snapped: (Option<f32>, Option<f32>),
        size: copilot::Size,
    ) -> (f32, f32) {
        if !self.snapping || self.grid <= 0 {
            return f;
        }
        let grid = self.grid as f32;
        let to = |v: f32, extent: u32| {
            let span = (extent.max(2) - 1) as f32;
            ((v * span / grid).round() * grid / span).clamp(0.0, 1.0)
        };
        (
            if snapped.0.is_some() {
                f.0
            } else {
                to(f.0, size.w)
            },
            if snapped.1.is_some() {
                f.1
            } else {
                to(f.1, size.h)
            },
        )
    }
}

/// How near a line a dragged handle must come to be pulled onto it, in
/// screen points.
const SNAP: f32 = 6.0;

/// The step the arrow keys ask for, in scene pixels: one, or ten with Shift.
fn nudge(ui: &egui::Ui) -> Option<(f32, f32)> {
    let mut step = (0.0, 0.0);
    ui.input_mut(|i| {
        for (key, dx, dy) in [
            (egui::Key::ArrowLeft, -1.0, 0.0),
            (egui::Key::ArrowRight, 1.0, 0.0),
            (egui::Key::ArrowUp, 0.0, -1.0),
            (egui::Key::ArrowDown, 0.0, 1.0),
        ] {
            let by = if i.consume_key(egui::Modifiers::SHIFT, key) {
                crate::COARSE_NUDGE as f32
            } else if i.consume_key(egui::Modifiers::NONE, key) {
                1.0
            } else {
                continue;
            };
            step = (step.0 + dx * by, step.1 + dy * by);
        }
    });
    (step != (0.0, 0.0)).then_some(step)
}
