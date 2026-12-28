// SPDX-License-Identifier: GPL-3.0-only
//! Scaling by the handles: several widgets as one, or one with its contents.

use copilot::Rect;
use copilot::widget::{NodeId, Tree};

use super::Gesture;
use crate::App;
use crate::handle::{Handle, resize};
use crate::outliner::typeface::{Before, rescaled};

/// A scaling drag in progress.
///
/// Every frame is worked out from the scene as it was when the drag began:
/// scaling what the last frame left would round the same widget twice a
/// frame and it would creep.
pub(crate) struct Scaling {
    text: String,
    tree: Tree,
    roots: Vec<NodeId>,
    from: Rect,
}

/// `from` dragged by `handle`, keeping its proportions when a corner is
/// what was taken hold of. The edge opposite stays where it is.
pub(crate) fn dragged(from: Rect, handle: Handle, dx: i32, dy: i32) -> Rect {
    use Handle::{BottomLeft, BottomRight, TopLeft, TopRight};
    let free = resize(from, handle, dx, dy);
    if !matches!(handle, TopLeft | TopRight | BottomLeft | BottomRight) {
        return free;
    }
    let (fw, fh) = (u64::from(from.size.w.max(1)), u64::from(from.size.h.max(1)));
    // Whichever axis the hand has taken further decides, so a diagonal drag
    // that wanders does not shrink the group back.
    let (w, h) = if u64::from(free.size.w) * fh >= u64::from(free.size.h) * fw {
        (
            free.size.w,
            ((u64::from(free.size.w) * fh + fw / 2) / fw).max(1) as u32,
        )
    } else {
        (
            ((u64::from(free.size.h) * fw + fh / 2) / fh).max(1) as u32,
            free.size.h,
        )
    };
    let left = match handle {
        TopLeft | BottomLeft => from.right() - w as i32,
        _ => from.left(),
    };
    let top = match handle {
        TopLeft | TopRight => from.bottom() - h as i32,
        _ => from.top(),
    };
    Rect::new(left, top, w, h)
}

impl App {
    /// The box round the whole selection on the display, when more than one
    /// widget is selected.
    pub(crate) fn group_box(&self) -> Option<Rect> {
        if self.extra.is_empty() {
            return None;
        }
        let tree = self.preview.tree.as_ref()?;
        let rects: Vec<Rect> = self
            .members()
            .into_iter()
            .filter_map(|id| tree.absolute_rect(id))
            .collect();
        crate::arrange::bounds(&rects)
    }

    /// Begin scaling the selection from the box it fills now.
    pub(super) fn begin_scaling(&mut self) -> Option<Rect> {
        let tree = self.preview.tree.as_ref()?;
        let from = match self.group_box() {
            Some(all) => all,
            None => tree.absolute_rect(self.selected?)?,
        };
        self.tools.scaling = Some(Scaling {
            text: self.text.clone(),
            tree: tree.clone(),
            roots: self.members(),
            from,
        });
        Some(from)
    }

    /// Scale what [`Self::begin_scaling`] took hold of so it fills `to`.
    pub(super) fn scale_to(&mut self, to: Rect) {
        let Some(s) = self.tools.scaling.as_ref() else {
            return;
        };
        let Some(out) = crate::rescale::scale_widgets(&s.text, &s.tree, &s.roots, s.from, to)
        else {
            return;
        };
        if out == self.text {
            return;
        }
        self.begin_edit(Some(Gesture {
            id: egui::Id::new("canvas scale"),
            ends: false,
        }));
        self.text = out;
        self.dirty = true;
        self.reload();
    }

    /// Let go of what [`Self::begin_scaling`] took hold of, cutting the
    /// labels that have a typeface an atlas at the size they ended up.
    ///
    /// Once, at the end, and not for every frame of a drag: each size passed
    /// through on the way would be an atlas left in the scene's folder.
    pub(crate) fn finish_scaling(&mut self) {
        let Some(s) = self.tools.scaling.take() else {
            return;
        };
        let (Some(dir), Some(tree)) = (self.fonts_dir(), self.preview.tree.as_ref()) else {
            return;
        };
        let now: Vec<Rect> = s
            .roots
            .iter()
            .filter_map(|&id| tree.absolute_rect(id))
            .collect();
        let Some(to) = crate::arrange::bounds(&now).filter(|_| self.text != s.text) else {
            return;
        };
        let before = Before {
            text: &s.text,
            tree: &s.tree,
            files: &self.preview.font_files,
        };
        let by = ((to.size.w, s.from.size.w), (to.size.h, s.from.size.h));
        if let Some((out, kept)) = rescaled(&before, &self.text, Some(&s.roots), by, &dir) {
            self.text = out;
            self.reload();
            if kept > 0 {
                self.status = format!("{kept} labels are too large to cut and kept their atlas");
            }
        }
    }

    /// The Scale window: a percentage for the selection and what is in it.
    pub(crate) fn scale_window(&mut self, ctx: &egui::Context) {
        let Some(mut percent) = self.tools.scale_window else {
            return;
        };
        let (mut open, mut apply) = (true, false);
        egui::Window::new("Scale")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Scales what is selected, and everything inside it, about its centre.");
                ui.horizontal(|ui| {
                    ui.label("Size");
                    ui.add(
                        egui::DragValue::new(&mut percent)
                            .range(5..=1000)
                            .suffix(" %"),
                    );
                    for (label, to) in [("Half", 50), ("Double", 200)] {
                        if ui.small_button(label).clicked() {
                            percent = to;
                        }
                    }
                });
                ui.weak("Text sizes and line widths follow. Text grows in whole steps.");
                ui.horizontal(|ui| {
                    let ready = self.selected.is_some() && percent != 100;
                    apply = ui.add_enabled(ready, egui::Button::new("Scale")).clicked();
                    if self.selected.is_none() {
                        ui.weak("Select a widget first.");
                    }
                });
            });
        self.tools.scale_window = open.then_some(percent);
        if apply {
            self.scale_selection(percent);
            self.tools.scale_window = Some(100);
        }
    }

    /// Scale the selection and its contents by `percent` about its centre.
    pub(crate) fn scale_selection(&mut self, percent: u32) {
        let Some(from) = self.begin_scaling() else {
            self.status = "Select a widget first".into();
            return;
        };
        let grow = |v: u32| ((u64::from(v) * u64::from(percent) + 50) / 100).max(1) as u32;
        let (w, h) = (grow(from.size.w), grow(from.size.h));
        let to = Rect::new(
            from.left() + (from.size.w as i32 - w as i32) / 2,
            from.top() + (from.size.h as i32 - h as i32) / 2,
            w,
            h,
        );
        self.scale_to(to);
        self.finish_scaling();
        self.gesture = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect = Rect::new(100, 100, 200, 100);

    #[test]
    fn a_corner_keeps_the_proportions_and_the_opposite_corner() {
        let out = dragged(R, Handle::BottomRight, 100, 0);
        assert_eq!(out, Rect::new(100, 100, 300, 150));
        let out = dragged(R, Handle::TopLeft, -200, 0);
        assert_eq!((out.right(), out.bottom()), (R.right(), R.bottom()));
        assert_eq!((out.size.w, out.size.h), (400, 200));
    }

    #[test]
    fn an_edge_stretches_one_way_only() {
        assert_eq!(
            dragged(R, Handle::Right, 50, 80),
            Rect::new(100, 100, 250, 100)
        );
    }

    const SCENE: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"name":"root","children":[
{"type":"panel","rect":[100,50,100,100],"name":"gauge","children":[
  {"type":"arc","rect":[10,10,80,80],"name":"ring","thickness":6}]},
{"type":"bar","rect":[200,50,50,100],"name":"beside"}]}}"##;

    #[test]
    fn scaling_by_percent_takes_the_contents_and_undoes_in_one_step() {
        let mut a = crate::tests::app(SCENE, "gauge");
        a.scale_selection(200);
        assert!(a.text.contains("[50, 0, 200, 200]"), "{}", a.text);
        assert!(a.text.contains("[20, 20, 160, 160]"), "{}", a.text);
        assert!(a.text.contains(r#""thickness":12"#), "{}", a.text);
        a.undo();
        assert_eq!(a.text, SCENE);
    }

    #[test]
    fn a_handle_of_the_group_box_scales_every_member() {
        let mut a = crate::tests::app(SCENE, "gauge");
        let beside = a.preview.tree.as_ref().unwrap().find("beside").unwrap();
        a.toggle(beside);
        assert_eq!(a.group_box(), Some(Rect::new(100, 50, 150, 100)));
        // Pressed on the box's bottom-right corner and pulled in by half.
        a.press(copilot::Point { x: 250, y: 150 }, 4, false, false);
        a.drag_to(copilot::Point { x: 175, y: 100 }, 1.0, false);
        assert!(a.text.contains("[100, 50, 50, 50]"), "{}", a.text);
        assert!(a.text.contains("[150, 50, 25, 50]"), "{}", a.text);
        assert!(a.text.contains("[5, 5, 40, 40]"), "{}", a.text);
    }
}
