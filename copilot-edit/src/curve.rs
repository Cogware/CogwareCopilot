// SPDX-License-Identifier: GPL-3.0-only
//! Shaping a curve on the preview instead of typing it as a row of numbers.
//!
//! A `segbar`'s `profile`, a `chart`'s `values` and a `line` or `polygon`'s
//! `points` are edited here. The mode takes the canvas over until Done,
//! because its handles sit on the very pixels a drag would otherwise use to
//! move the widget. Each change is spliced into the text at once, so the
//! preview follows the hand, and a whole drag is one undo step.

mod dims;
mod edges;
#[cfg(test)]
mod interaction_tests;
mod panel;
mod pieces;
mod pointer;
mod sketch;
mod toolbar;
mod tools;

use copilot::widget::{Kind, NodeId};

use crate::App;
use crate::canvas::Gesture;
pub(crate) use edges::EDGES;

/// The colour of a handle, and of the curve joining them.
const HANDLE: egui::Color32 = egui::Color32::from_rgb(255, 0, 255);
/// The handle under the pointer, or last touched.
const ACTIVE: egui::Color32 = egui::Color32::from_rgb(80, 200, 255);
/// How much of the screen a handle takes, in points.
const GRAB: f32 = 5.0;
/// The whole box as an outline, which is what a filled piece with no
/// outline of its own starts from.
const BOX: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
/// Screen points kept clear around a curve's box when it is framed, so the
/// handles on its edges stay reachable.
const FRAME_MARGIN: f32 = 30.0;

/// Which curve a widget carries, and how its numbers reach the screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shape {
    /// A row of heights, one per cell, measured across a bank from its base
    /// edge. The position along the bank is the index, not the author's to
    /// move: cell three is cell three.
    Envelope {
        /// Whether the bank's cells stack upwards rather than run rightwards.
        vertical: bool,
    },
    /// A row of heights across the box, evenly spaced: a chart's series.
    Series,
    /// Free points, each an `(x, y)` fraction of the box.
    Points,
}

impl Shape {
    /// The curve a kind carries, and the field it is written to.
    pub(crate) fn of(kind: &Kind) -> Option<(Shape, &'static str)> {
        match kind {
            Kind::SegBar { vertical, .. } => Some((
                Shape::Envelope {
                    vertical: *vertical,
                },
                "profile",
            )),
            Kind::Chart { .. } => Some((Shape::Series, "values")),
            Kind::Line { .. }
            | Kind::Polygon { .. }
            | Kind::Metal(_)
            | Kind::Sweep(_)
            | Kind::Panel { .. }
            | Kind::Led { .. }
            | Kind::RoundRect { .. } => Some((Shape::Points, "points")),
            _ => None,
        }
    }

    /// What the button offering it should say.
    pub(crate) fn verb(self) -> &'static str {
        match self {
            Shape::Envelope { .. } => "Edit profile…",
            Shape::Series => "Edit values…",
            Shape::Points => "Edit points…",
        }
    }

    /// The fewest points a kind's curve can be cut down to: a filled piece
    /// needs three to enclose anything.
    fn least(kind: &Kind) -> usize {
        match kind {
            Kind::Polygon { .. }
            | Kind::Metal(_)
            | Kind::Panel { .. }
            | Kind::Led { .. }
            | Kind::RoundRect { .. } => 3,
            _ => 1,
        }
    }

    /// The corner radius of a kind whose outline can be rounded.
    pub(super) fn radius(kind: &Kind) -> Option<u32> {
        match kind {
            Kind::Panel { .. } => Some(0),
            _ => outline_of(kind).map(|outline| outline.radius),
        }
    }

    /// Whether a handle's position along the curve is the author's to move:
    /// a polyline's is, a row of cells or samples is not.
    fn free_x(self) -> bool {
        matches!(self, Shape::Points)
    }
}

/// The outline a filled kind carries.
pub(crate) fn outline_of(kind: &Kind) -> Option<&copilot::widget::outline::Outline> {
    match kind {
        Kind::Polygon { outline, .. } | Kind::RoundRect { outline, .. } => Some(outline),
        Kind::Metal(metal) => Some(&metal.outline),
        Kind::Led { print, .. } => Some(&print.shape),
        _ => None,
    }
}

/// A curve as the gestures below hand it back: the new handles, and the
/// gesture they belong to so a whole drag is one undo step.
type Edit = (Vec<(f32, f32)>, Option<Gesture>);

/// A curve being shaped, and the state of the gesture shaping it.
pub(crate) struct CurveEdit {
    /// The widget whose curve this is.
    pub node: NodeId,
    /// Which of its fields the numbers are written back to.
    pub field: &'static str,
    /// How the numbers reach the screen.
    pub shape: Shape,
    /// The handle being dragged, if one is.
    drag: Option<usize>,
    /// The handle a click last landed on, which Delete removes.
    picked: Option<usize>,
    /// The other handles selected with it, which move and are removed
    /// with it.
    also: Vec<usize>,
    /// The notch the pane last described, kept so a second one matches.
    notch: tools::Notch,
    /// Which piece of a lamp made of several is being shaped.
    piece: usize,
    /// Where the handle being dragged was when the drag began, which is
    /// what a drag held to one axis is held to.
    drag_from: Option<(f32, f32)>,
    /// The lines the dragged handle has snapped onto, across and down, as
    /// fractions of the box.
    guides: (Option<f32>, Option<f32>),
    /// Whether the widget has been brought to fill the view yet. Once: after
    /// that the wheel and the middle button are the author's.
    framed: bool,
    /// The framing to put back on Done.
    camera_before: crate::view::Camera,
    /// How long the undo stack was when the mode began; the toolbar's Undo
    /// stops there.
    history_start: usize,
    /// How many of the mode's own edits are waiting on the redo stack.
    redo_steps: usize,
}

impl CurveEdit {
    /// Have the widget brought to fill the view again on the next frame.
    pub(super) fn refit(&mut self) {
        self.framed = false;
    }
}

/// The handles a kind's curve currently has, as `(x, y)` fractions of the
/// widget's box with `y` measured down from the top, the way the screen is.
fn handles(kind: &Kind, shape: Shape) -> Vec<(f32, f32)> {
    match (kind, shape) {
        (Kind::SegBar { profile, .. }, Shape::Envelope { vertical }) => {
            let n = profile.len();
            profile
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    // The middle of the cell it belongs to, along the bank.
                    let along = (i as f32 + 0.5) / n.max(1) as f32;
                    // Cut from the base edge: the bottom of a horizontal bank,
                    // the left of a vertical one.
                    if vertical {
                        (v.clamp(0.0, 1.0), 1.0 - along)
                    } else {
                        (along, 1.0 - v.clamp(0.0, 1.0))
                    }
                })
                .collect()
        }
        (Kind::Chart { values, .. }, Shape::Series) => {
            let n = values.len();
            values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = if n > 1 {
                        i as f32 / (n - 1) as f32
                    } else {
                        0.5
                    };
                    (x, 1.0 - v.clamp(0.0, 1.0))
                })
                .collect()
        }
        (Kind::Line { points, .. }, Shape::Points) => points.clone(),
        (Kind::Sweep(sweep), Shape::Points) => sweep.points.clone(),
        (kind, Shape::Points)
            if outline_of(kind).is_some_and(|o| o.points.len() >= Shape::least(kind)) =>
        {
            outline_of(kind)
                .map(|o| o.points.clone())
                .unwrap_or_default()
        }
        // A filled piece with no outline of its own is its box, and that is
        // where shaping it starts. Nothing is written until a point moves.
        (_, Shape::Points) if Shape::least(kind) == 3 => BOX.to_vec(),
        _ => Vec::new(),
    }
}

/// A fraction as the scene writes it. Four places is a quarter of a pixel
/// on the widest panel there is, and a point nobody moved comes back as it
/// was typed.
fn num(v: f32) -> String {
    let s = format!("{:.4}", v.clamp(0.0, 1.0));
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The scene-file text for `pts`, written back the way the field wants it.
fn to_scene(pts: &[(f32, f32)], shape: Shape) -> String {
    let n = num;
    match shape {
        Shape::Envelope { vertical } => {
            let vals: Vec<String> = pts
                .iter()
                .map(|(x, y)| n(if vertical { *x } else { 1.0 - *y }))
                .collect();
            format!("[{}]", vals.join(", "))
        }
        Shape::Series => {
            let vals: Vec<String> = pts.iter().map(|(_, y)| n(1.0 - *y)).collect();
            format!("[{}]", vals.join(", "))
        }
        Shape::Points => {
            let vals: Vec<String> = pts
                .iter()
                .map(|(x, y)| format!("[{}, {}]", n(*x), n(*y)))
                .collect();
            format!("[{}]", vals.join(", "))
        }
    }
}

impl App {
    /// Begin shaping the selected widget's curve.
    pub(crate) fn start_curve(&mut self, node: NodeId, shape: Shape, field: &'static str) {
        if self.preview.error.is_some() {
            self.status = "Correct the scene source before editing its curve.".into();
            return;
        }
        self.curve = Some(CurveEdit {
            node,
            field,
            shape,
            drag: None,
            picked: None,
            also: Vec::new(),
            notch: tools::Notch::default(),
            piece: 0,
            drag_from: None,
            guides: (None, None),
            framed: false,
            camera_before: self.camera,
            history_start: self.undo.len(),
            redo_steps: 0,
        });
        self.gesture = None;
        // A handle five points wide on a bank drawn a tenth of life size is
        // not a target, so the widget is brought to fill the view.
        if let Some(r) = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.absolute_rect(node))
        {
            self.camera.focus(r, self.preview.scene_size());
        }
        self.status.clear();
    }

    /// Bring the curve's widget to fill the available panel, once, including
    /// on a rig's later displays.
    pub(crate) fn frame_curve(
        &mut self,
        extent: (u32, u32),
        offset: (i32, i32),
        available: (f32, f32),
    ) {
        let Some(curve) = self.curve.as_mut().filter(|c| !c.framed) else {
            return;
        };
        curve.framed = true;
        let node = curve.node;
        let Some(rect) = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.absolute_rect(node))
        else {
            return;
        };
        let rect = copilot::Rect::new(
            rect.left().saturating_add(offset.0),
            rect.top().saturating_add(offset.1),
            rect.size.w,
            rect.size.h,
        );
        self.camera.focus(rect, extent);
        let fit = ((available.0 - FRAME_MARGIN).max(1.0) / rect.size.w.max(1) as f32)
            .min((available.1 - FRAME_MARGIN).max(1.0) / rect.size.h.max(1) as f32);
        let before = self.camera.zoom.unwrap_or(1.0);
        let scale = fit.clamp(crate::view::MIN_ZOOM, crate::view::MAX_ZOOM);
        self.camera.zoom = Some(scale);
        self.camera.pan.0 *= scale / before;
        self.camera.pan.1 *= scale / before;
    }

    /// Stop shaping, leaving the curve as the text now has it.
    pub(crate) fn finish_curve(&mut self) {
        if let Some(curve) = self.curve.take() {
            self.camera = curve.camera_before;
        }
        self.gesture = None;
        self.status.clear();
    }

    /// Remove the selected handles.
    fn delete_curve_point(&mut self) {
        if self.preview.error.is_some() {
            return;
        }
        let Some(c) = self.curve.as_ref() else { return };
        let least = self.curve_least();
        let mut pts = self.curve_handles();
        let mut gone: Vec<usize> = c.chosen().into_iter().filter(|&i| i < pts.len()).collect();
        if gone.is_empty() {
            return;
        }
        if pts.len() - gone.len() < least {
            self.status = format!("This shape needs at least {least} of its points.");
            return;
        }
        // Last first, so each removal leaves the earlier indices alone.
        gone.sort_unstable_by(|a, b| b.cmp(a));
        let mut corners = self.curve_corners();
        for i in gone {
            if let Some(corners) = corners.as_mut() {
                corners.remove(i);
            }
            pts.remove(i);
        }
        if let Some(c) = self.curve.as_mut() {
            c.pick(None);
            c.drag = None;
        }
        self.write_curve(&pts, corners.as_deref(), None);
    }

    /// The cut at each corner of the outline being shaped, or `None` for a
    /// curve that is not an outline.
    pub(super) fn curve_corners(&self) -> Option<Vec<copilot::widget::outline::Corner>> {
        if let Some((pieces, at)) = self.curve_pieces() {
            // Closed, and with corners nothing can be done to.
            let sharp = copilot::widget::outline::Corner::Sharp;
            return (pieces[at].width.is_none()).then(|| vec![sharp; pieces[at].points.len()]);
        }
        let c = self.curve.as_ref()?;
        let kind = &self.preview.tree.as_ref()?.get(c.node)?.kind;
        (c.shape == Shape::Points && Shape::least(kind) == 3)
            .then(|| sketch::every_corner(outline_of(kind), self.curve_handles().len()))
    }

    /// The cut a corner of the outline being shaped takes when its point
    /// says nothing of its own.
    pub(super) fn usual_corner(&self) -> copilot::widget::outline::Corner {
        use copilot::widget::outline::Corner;
        let radius = self
            .curve
            .as_ref()
            .and_then(|c| self.preview.tree.as_ref()?.get(c.node))
            .and_then(|n| Shape::radius(&n.kind))
            .unwrap_or(0);
        if radius > 0 {
            Corner::Fillet(radius)
        } else {
            Corner::Sharp
        }
    }

    /// Write the curve being shaped back to the scene: its points, and for
    /// an outline the cut at each of them.
    pub(super) fn write_curve(
        &mut self,
        pts: &[(f32, f32)],
        corners: Option<&[copilot::widget::outline::Corner]>,
        g: Option<Gesture>,
    ) {
        let Some(c) = self.curve.as_ref() else { return };
        let shape = c.shape;
        let text = match (self.pieces_text(pts), corners) {
            (Some(text), _) => text,
            (None, Some(corners)) => sketch::outline_text(pts, corners, self.usual_corner()),
            (None, None) => to_scene(pts, shape),
        };
        self.write_points(&text, g);
    }

    /// Write `text` to the field being shaped, as one of the mode's own
    /// edits.
    fn write_points(&mut self, text: &str, g: Option<Gesture>) {
        let Some(c) = self.curve.as_mut() else { return };
        c.redo_steps = 0;
        let (node, field) = (c.node, c.field);
        self.reserve_curve_history();
        self.set_field_of(node, g, field, text);
    }

    /// The handles of the curve being shaped, read fresh from the tree.
    fn curve_handles(&self) -> Vec<(f32, f32)> {
        if let Some((mut pieces, at)) = self.curve_pieces() {
            return pieces.swap_remove(at).points;
        }
        let Some(c) = self.curve.as_ref() else {
            return Vec::new();
        };
        self.preview
            .tree
            .as_ref()
            .and_then(|t| t.get(c.node))
            .map(|n| edges::of(&n.kind, c.field).unwrap_or_else(|| handles(&n.kind, c.shape)))
            .unwrap_or_default()
    }
}

/// Where a new point belongs in the row.
///
/// An envelope and a series are read in order along the axis, so a point
/// dropped in the middle belongs in the middle; a polyline is a path, and a
/// point belongs on the leg the click was nearest to.
fn insert_at(pts: &[(f32, f32)], new: (f32, f32), shape: Shape) -> usize {
    if pts.is_empty() {
        return 0;
    }
    match shape {
        Shape::Envelope { vertical } => {
            // The handles run along the bank; for a vertical one that is up
            // the screen, which is backwards in y.
            let key = |p: &(f32, f32)| if vertical { 1.0 - p.1 } else { p.0 };
            let k = key(&new);
            pts.iter().position(|p| key(p) > k).unwrap_or(pts.len())
        }
        Shape::Series => pts.iter().position(|p| p.0 > new.0).unwrap_or(pts.len()),
        Shape::Points => {
            // Distance to the segment, not its midpoint: a short nearby
            // leg must not steal a click near the end of a long one.
            let dist = |a: (f32, f32), b: (f32, f32)| {
                let delta = (b.0 - a.0, b.1 - a.1);
                let length_sq = delta.0 * delta.0 + delta.1 * delta.1;
                let t = if length_sq > 0.0 {
                    (((new.0 - a.0) * delta.0 + (new.1 - a.1) * delta.1) / length_sq)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (a.0 + delta.0 * t - new.0).powi(2) + (a.1 + delta.1 * t - new.1).powi(2)
            };
            (1..pts.len())
                .min_by(|&i, &j| dist(pts[i - 1], pts[i]).total_cmp(&dist(pts[j - 1], pts[j])))
                .unwrap_or(pts.len())
        }
    }
}

#[cfg(test)]
mod tests;
