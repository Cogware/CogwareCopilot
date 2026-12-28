// SPDX-License-Identifier: GPL-3.0-only
//! The preview, and everything a pointer can do to it.
//!
//! Hovering, selecting, dragging, resizing, snapping, the rubber band, the
//! right-click menu, and zoom and pan. Apart from the rest of the chrome
//! because this is the only panel where a click means something about the
//! scene rather than about the editor.

mod chrome;
mod gaps;
mod paint;
pub(crate) mod scale;
#[cfg(test)]
mod tests;

use copilot::widget::NodeId;

use crate::drive::Driver;
use crate::handle::{Handle, hit_handle, resize};
use crate::menu;
use crate::snap::{Guides, snap_delta, snap_to_grid};
use crate::{App, SNAP_PX, rect_text};

/// The outline around the widget under the pointer, and the rubber band.
const HOVER: egui::Color32 = egui::Color32::from_rgba_premultiplied(80, 200, 255, 200);

/// The outline around the selection, and the guides.
///
/// Magenta for the same reason the missing-asset placeholder is: no scene
/// ever chooses it, so it cannot be mistaken for content.
const SELECT: egui::Color32 = egui::Color32::from_rgb(255, 0, 255);

const PRIMARY: egui::PointerButton = egui::PointerButton::Primary;

impl App {
    /// The preview, and everything a pointer can do to it.
    pub(crate) fn canvas(&mut self, ctx: &egui::Context, now_us: u64, delta_us: u64) {
        let mut cmd = None;
        let mut switch = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            let blocked = self.document_blocked();
            if blocked {
                ui.disable();
            }
            if self.curve.is_none() {
                self.canvas_header(ui);
            }
            let editable = !blocked && self.preview.error.is_none() && self.preview.tree.is_some();
            // The view is settled before the frame is drawn: the handles are
            // sized in scene pixels but aimed at in screen points, so the
            // scale has to be known before anything is rasterised.
            let area = ui.available_rect_before_wrap();
            let scene = self.preview.scene_size();
            let avail_min = (area.min.x, area.min.y);
            let avail_size = (area.width(), area.height());
            // The camera frames the whole row of displays; the active one's
            // view is that, shifted to where it sits in the row. With no rig
            // the row is the scene and the shift is nothing.
            let row = crate::layout::row(&self.display_sizes());
            let extent = row.size;
            let at = self.active_display().unwrap_or(0);
            let offset = row.offsets.get(at).copied().unwrap_or((0, 0));
            self.frame_curve(extent, offset, avail_size);
            let view_all = self.camera.view(extent, avail_min, avail_size);
            let view = view_all.shifted(offset);
            self.look_at = Some(view.to_scene((area.center().x, area.center().y)));

            // The letterbox around the image. Registered before the image so
            // the image wins where they overlap. A click on the bare panel
            // means "nothing", which is the only way to select nothing with
            // the mouse, and a drag from it is a rubber band.
            let backdrop = ui.interact(
                area,
                ui.id().with("backdrop"),
                egui::Sense::click_and_drag(),
            );

            // The dummy values go onto the tree just before it is drawn and
            // come off straight after, so the tree the inspector reads holds
            // what the file says rather than wherever a sweep has got to.
            let driven = match self.preview.tree.as_mut() {
                Some(t) => self.driver.apply(t, &self.preview.bindings),
                None => Vec::new(),
            };
            if let Some((w, h, rgba)) = self.preview.frame(
                now_us,
                delta_us,
                // No resize squares under the point handles while a curve is
                // being shaped: they are not what a drag there would take.
                self.selected.filter(|_| editable && self.curve.is_none()),
                view.grab(),
                self.rig.as_ref().map_or(&[], |r| r.rig.menus.as_slice()),
            ) {
                let (img, filter) = frame_image(rgba, (w, h), view.shown(scene), view.scale);
                match &mut self.texture {
                    Some(t) => t.set(img, filter),
                    None => self.texture = Some(ctx.load_texture("preview", img, filter)),
                }
            }
            if let Some(t) = self.preview.tree.as_mut() {
                Driver::restore(t, driven);
            }
            // The displays not being edited, drawn in their places. A click
            // on one makes it the one being edited, after this frame: the
            // swap replaces the tree everything below is about to read.
            switch = self.draw_others(ui, ctx, &view_all, &row, now_us, delta_us);
            let Some(texture) = self.texture.as_ref().map(|t| t.id()) else {
                self.canvas_navigation(ui, area, extent, view_all.scale);
                self.canvas_empty(ui, area);
                return;
            };

            let (sw, sh) = view.shown(scene);
            let placed = egui::Rect::from_min_size(
                egui::pos2(view.origin.0, view.origin.1),
                egui::vec2(sw, sh),
            );
            // `put` rather than a centred layout: it returns a response whose
            // rect is the image, where a justified layout reports the space
            // the widget was allotted and leaves every click offset by the
            // letterboxing.
            let resp = ui.put(
                placed,
                egui::Image::new((texture, egui::vec2(sw, sh)))
                    .sense(egui::Sense::click_and_drag()),
            );
            if self.preview.shape == copilot::scene::Shape::Round {
                crate::layout::mask_round(ui, placed);
            }
            self.outline_active(ui, placed);
            // Shaping a curve takes the canvas: its handles sit on the very
            // pixels a selection drag would use, and one gesture cannot mean
            // both. Everything below -- picking, dragging, the marquee, the
            // context menu -- is held until Done.
            if self.curve.is_some() {
                self.canvas_navigation(ui, area, extent, view_all.scale);
                self.curve_overlay(ui, &view);
                return;
            }
            let panning = self.canvas_navigation(ui, area, extent, view_all.scale);
            if !editable {
                self.hover = None;
                // An invalid source may still be in a text-edit gesture;
                // only an interrupted canvas drag belongs to this panel.
                if self.drag.take().is_some() {
                    self.gesture = None;
                }
                self.marquee = None;
                self.group.clear();
                self.guides = Guides::default();
                return;
            }
            let to_scene = |p: egui::Pos2| view.to_scene((p.x, p.y));
            // Shift or Ctrl adds to the selection rather than replacing it;
            // both, because each is what some other editor taught someone.
            let shift = ctx.input(|i| i.modifiers.shift || i.modifiers.command);

            // What is under the pointer, for the outline and the cursor. Only
            // while nothing is being dragged: mid-drag the outline would
            // flicker between the widget being moved and whatever it passes
            // over.
            if (resp.hovered() || backdrop.hovered())
                && !panning
                && self.drag.is_none()
                && self.marquee.is_none()
                && let Some(pos) = ctx.pointer_latest_pos()
            {
                let p = to_scene(pos);
                self.hover = self.pick(p);
                if let Some(id) = self.hover {
                    resp.clone().on_hover_text(self.describe(id));
                }
                // A resize cursor over a handle says what a press will do
                // before it is made.
                if let Some(h) = self
                    .handle_at(p, view.grab())
                    .or_else(|| self.hover.map(|_| Handle::Body))
                {
                    ctx.set_cursor_icon(cursor_for(h));
                } else {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
            if backdrop.hovered() {
                self.hover = None;
            }

            // A press begins a drag. The handles are tested where the button
            // went *down*, not where the pointer is once egui has decided
            // this is a drag: that is six points on, and a handle's whole
            // target is six points wide.
            if (resp.drag_started_by(PRIMARY) || backdrop.drag_started_by(PRIMARY))
                && let Some(press) = ctx.input(|i| i.pointer.press_origin())
            {
                let alt = ctx.input(|i| i.modifiers.alt);
                self.press(to_scene(press), view.grab(), shift, alt);
            }
            let pos = ctx.input(|i| i.pointer.interact_pos());
            if (resp.dragged_by(PRIMARY) || backdrop.dragged_by(PRIMARY))
                && let Some(pos) = pos
            {
                let now = to_scene(pos);
                if self.drag.is_some() {
                    self.drag_to(now, view.scale, ctx.input(|i| i.modifiers.command));
                } else if let Some((from, _)) = self.marquee {
                    self.marquee = Some((from, now));
                }
            }
            if resp.drag_stopped_by(PRIMARY) || backdrop.drag_stopped_by(PRIMARY) {
                if let Some((a, b)) = self.marquee.take() {
                    self.marquee_select(a, b, shift);
                }
                self.drag = None;
                self.finish_scaling();
                self.group.clear();
                self.guides = Guides::default();
                // The next edit is a new undo step.
                self.gesture = None;
            }
            if !panning {
                if let Some((_, _, handle)) = self.drag {
                    ctx.set_cursor_icon(if handle == Handle::Body {
                        egui::CursorIcon::Grabbing
                    } else {
                        cursor_for(handle)
                    });
                } else if self.marquee.is_some() {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }

            self.draw_grid(ui, placed, &view, scene);
            self.draw_overlays(ui, placed, &view);

            // A click selects what is under it, and a click on nothing
            // clears the selection. With Shift it adds to it or takes from
            // it instead. Right-click does the same and then opens the menu,
            // so the menu is always about what was clicked.
            if resp.clicked()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                let hit = self.pick(to_scene(pos));
                match (shift, hit) {
                    (true, Some(id)) => self.toggle(id),
                    (true, None) => {}
                    (false, hit) => self.select(hit),
                }
            }
            if resp.secondary_clicked()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                let hit = self.pick(to_scene(pos));
                if !hit.is_some_and(|id| self.is_selected(id)) {
                    self.select(hit);
                }
            }
            if (backdrop.clicked() || backdrop.secondary_clicked()) && !shift {
                self.select(None);
            }
            let what = self.selection_label();
            let several = !self.extra.is_empty();
            resp.context_menu(|ui| cmd = menu::context_menu(ui, what.as_deref(), several));
            backdrop.context_menu(|ui| cmd = cmd.or(menu::context_menu(ui, None, false)));
        });
        if let Some(c) = cmd {
            self.run(c);
        }
        if let Some(i) = switch {
            self.activate(i);
            if self.preview.error.is_some() {
                self.pane = crate::Pane::Source;
            }
        }
    }

    /// The handle of the primary selection under `p`, if any.
    fn handle_at(&self, p: copilot::Point, grab: i32) -> Option<Handle> {
        // Several widgets share one set of handles, on the box round them all.
        if let Some(all) = self.group_box() {
            return hit_handle(all, p, grab).filter(|h| *h != Handle::Body);
        }
        let id = self.selected?;
        let screen = self.preview.tree.as_ref()?.absolute_rect(id)?;
        hit_handle(screen, p, grab)
    }

    /// What a press at `p` takes hold of: a handle of the primary, a widget
    /// to move, or nothing, in which case a rubber band starts.
    ///
    /// A press on something not selected selects it and drags it in one
    /// motion; a press on something already selected drags the whole
    /// selection with it.
    ///
    /// A handle scales rather than resizes when it is the group's, or when
    /// `with_contents` asks for a single widget's children to follow it.
    fn press(&mut self, p: copilot::Point, grab: i32, shift: bool, with_contents: bool) {
        let rect_of = |app: &App, id: NodeId| app.preview.tree.as_ref()?.get(id).map(|n| n.rect);
        let handle = self.handle_at(p, grab).filter(|h| *h != Handle::Body);
        if let Some(h) = handle
            && (with_contents || !self.extra.is_empty())
            && let Some(from) = self.begin_scaling()
        {
            self.drag = Some((p, from, h));
            return;
        }
        if let Some(h) = handle
            && let Some(id) = self.selected
            && let Some(start) = rect_of(self, id)
        {
            self.group = vec![(id, start)];
            self.drag = Some((p, start, h));
            return;
        }
        let Some(id) = self.pick(p) else {
            self.marquee = Some((p, p));
            return;
        };
        if shift {
            self.toggle(id);
        } else if !self.is_selected(id) {
            self.select(Some(id));
        }
        if !self.is_selected(id) {
            return;
        }
        self.make_primary(id);
        self.group = self
            .members()
            .into_iter()
            .filter_map(|m| Some((m, rect_of(self, m)?)))
            .collect();
        if let Some(start) = rect_of(self, id) {
            self.drag = Some((p, start, Handle::Body));
        }
    }

    /// Move the drag to `now`, snapping the primary and carrying the rest.
    fn drag_to(&mut self, now: copilot::Point, scale: f32, free: bool) {
        let Some((from, start, grabbed)) = self.drag else {
            return;
        };
        let Some(id) = self.selected else { return };
        let (mut dx, mut dy) = (now.x.saturating_sub(from.x), now.y.saturating_sub(from.y));
        if self.tools.scaling.is_some() {
            return self.scale_to(scale::dragged(start, grabbed, dx, dy));
        }
        // Ctrl held down turns snapping off for this drag alone. The checkbox
        // is for a session, and the moment a snap is wrong is not the moment
        // to go and find it.
        let snapping = self.snapping && !free;
        // A tolerance in screen points, not scene pixels: how close is "close
        // enough" is a question about the hand holding the mouse, and the
        // answer must not change when the preview is scaled.
        let tol = if snapping {
            ((SNAP_PX / scale).round() as i32).max(1)
        } else {
            0
        };
        let targets = self.snap_targets(id);
        let guides;
        (dx, dy, guides) = snap_delta(start, grabbed, dx, dy, &targets, tol);
        // Second, and only where a neighbour has not already claimed the axis.
        if snapping {
            (dx, dy) = snap_to_grid(start, grabbed, dx, dy, self.grid, guides);
        }
        self.guides = guides;
        // One undo step for the whole drag, however many frames and widgets
        // it touches. Written only where it differs from what the tree holds,
        // so a drag that returns to where it began still lands there.
        let g = Some(Gesture {
            id: egui::Id::new("canvas drag"),
            ends: false,
        });
        for (member, began) in self.group.clone() {
            let out = resize(began, grabbed, dx, dy);
            let held = self
                .preview
                .tree
                .as_ref()
                .and_then(|t| t.get(member))
                .map(|n| n.rect);
            if held != Some(out) {
                self.set_field_of(member, g, "rect", &rect_text(out));
            }
        }
    }

    /// What the right-click menu is about.
    fn selection_label(&self) -> Option<String> {
        match self.members().len() {
            0 => None,
            1 => self.selected.map(|id| self.describe(id)),
            n => Some(format!("{n} selected")),
        }
    }
}

/// A rendered frame as the texture to show it with.
///
/// Shown smaller than life it is shrunk here with every pixel counted and the
/// GPU smooths the fraction left; at life size or larger it goes up as it is,
/// nearest-sampled, so a zoomed pixel stays a crisp square.
pub(crate) fn frame_image(
    rgba: &[u8],
    (w, h): (usize, usize),
    shown: (f32, f32),
    scale: f32,
) -> (egui::ColorImage, egui::TextureOptions) {
    if scale < 1.0 {
        let (tw, th) = (
            (shown.0.round() as usize).max(1),
            (shown.1.round() as usize).max(1),
        );
        let small = crate::shrink::shrink(rgba, w, h, tw, th);
        (
            egui::ColorImage::from_rgba_unmultiplied([tw, th], &small),
            egui::TextureOptions::LINEAR,
        )
    } else {
        (
            egui::ColorImage::from_rgba_unmultiplied([w, h], rgba),
            egui::TextureOptions::NEAREST,
        )
    }
}

/// The cursor that says what dragging `h` will do.
fn cursor_for(h: Handle) -> egui::CursorIcon {
    match h {
        Handle::Body => egui::CursorIcon::Grab,
        Handle::TopLeft | Handle::BottomRight => egui::CursorIcon::ResizeNwSe,
        Handle::TopRight | Handle::BottomLeft => egui::CursorIcon::ResizeNeSw,
        Handle::Left | Handle::Right => egui::CursorIcon::ResizeHorizontal,
        Handle::Top | Handle::Bottom => egui::CursorIcon::ResizeVertical,
    }
}

/// A continuing interaction that edits are grouped under for undo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Gesture {
    /// What is being interacted with.
    pub id: egui::Id,
    /// Whether this edit is the gesture's last.
    pub ends: bool,
}

/// The gesture a widget's response is part of, if any.
///
/// A drag or a focused text field is a gesture in progress and its release
/// is the end; a click is neither, and each one is its own undo step.
pub(crate) fn gesture(r: &egui::Response) -> Option<Gesture> {
    let going = r.dragged() || r.has_focus();
    let ending = r.drag_stopped() || r.lost_focus();
    (going || ending).then_some(Gesture {
        id: r.id,
        ends: !going,
    })
}

/// Whether a response represents a person changing something.
///
/// `Response::changed` alone is not that: a control showing an animated or
/// swept value reports a change every frame, and writing that back would
/// bake the animation's position into the scene. A commit needs a hand.
pub(crate) fn committed(r: &egui::Response) -> bool {
    r.changed()
        && (r.dragged() || r.drag_stopped() || r.clicked() || r.has_focus() || r.lost_focus())
}
