// SPDX-License-Identifier: GPL-3.0-only
//! A lamp's shape made of several pieces: which one is being shaped, and
//! adding, taking away and choosing them.
//!
//! The rest of the mode shapes one row of points and knows nothing of this.
//! A piece is read out of the scene to be shaped and written back among the
//! others, which stay as they were.

use copilot::widget::Kind;

use super::sketch::Point;
use super::{Shape, num, outline_of};
use crate::App;
use crate::canvas::{Gesture, committed, gesture};

/// One piece of a lamp's shape.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    /// The points it runs through.
    pub points: Vec<Point>,
    /// How thick it is, for an open line; `None` for a filled outline.
    pub width: Option<u32>,
}

/// What a new outline starts as: a square in the middle.
const SQUARE: [Point; 4] = [(0.35, 0.35), (0.65, 0.35), (0.65, 0.65), (0.35, 0.65)];

/// What a new line starts as.
const DASH: [Point; 2] = [(0.25, 0.5), (0.75, 0.5)];

/// The pieces `kind` is drawn from, outlines before lines. Empty for a
/// lamp of one outline, whose corners can be cut, and for any other kind.
pub(super) fn of(kind: &Kind) -> Vec<Piece> {
    let Kind::Led { print, .. } = kind else {
        return Vec::new();
    };
    if print.parts.is_empty() && print.strokes.is_empty() {
        return Vec::new();
    }
    let outlines = print.outlines().map(|points| Piece {
        points: points.to_vec(),
        width: None,
    });
    let lines = print.strokes.iter().map(|line| Piece {
        points: line.points.clone(),
        width: Some(line.width),
    });
    outlines.chain(lines).collect()
}

/// The pieces of `kind`, a lamp of one outline or none being one piece.
fn all(kind: &Kind) -> Vec<Piece> {
    let pieces = of(kind);
    if pieces.is_empty() {
        let points = super::handles(kind, Shape::Points);
        return vec![Piece {
            points,
            width: None,
        }];
    }
    pieces
}

/// `pieces` as the scene writes them. One outline alone is written the
/// plain way, and can have its corners cut again.
fn text(pieces: &[Piece]) -> String {
    let points = |points: &[Point]| {
        let pairs: Vec<String> = points
            .iter()
            .map(|(x, y)| format!("[{}, {}]", num(*x), num(*y)))
            .collect();
        format!("[{}]", pairs.join(", "))
    };
    if let [only] = pieces
        && only.width.is_none()
    {
        return points(&only.points);
    }
    let entries: Vec<String> = pieces
        .iter()
        .map(|piece| match piece.width {
            None => points(&piece.points),
            Some(width) => {
                let line = points(&piece.points);
                format!("{{ \"line\": {line}, \"width\": {width} }}")
            }
        })
        .collect();
    format!("[{}]", entries.join(", "))
}

/// What the pane's list of pieces asked for.
pub(super) enum Change {
    /// Shape piece `0` instead.
    Pick(usize),
    /// Add an outline, or with `true` a line, and shape it.
    Add(bool),
    /// Take away the piece being shaped.
    Remove,
    /// Make the line being shaped this thick.
    Width(u32, Option<Gesture>),
}

/// The list of a lamp's pieces, with `at` the one being shaped.
pub(super) fn rows(ui: &mut egui::Ui, kind: &Kind, at: usize) -> Option<Change> {
    if !matches!(kind, Kind::Led { .. }) {
        return None;
    }
    let pieces = all(kind);
    let at = at.min(pieces.len() - 1);
    let mut change = None;
    ui.strong("Pieces");
    ui.separator();
    for (i, piece) in pieces.iter().enumerate() {
        let title = match piece.width {
            None => format!("Outline {}", i + 1),
            Some(_) => format!("Line {}", i + 1),
        };
        if ui.selectable_label(i == at, title).clicked() && i != at {
            change = Some(Change::Pick(i));
        }
    }
    if let Some(mut width) = pieces[at].width {
        ui.horizontal(|ui| {
            ui.label("Line width");
            let r = ui.add(
                egui::DragValue::new(&mut width)
                    .range(1..=256)
                    .suffix(" px"),
            );
            if committed(&r) {
                change = Some(Change::Width(width, gesture(&r)));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Add outline")
            .on_hover_text(
                "Another filled piece. One drawn inside another is cut out of it. Corners \
                 are rounded only on a lamp with a single outline.",
            )
            .clicked()
        {
            change = Some(Change::Add(false));
        }
        if ui
            .button("Add line")
            .on_hover_text("An open line with a width of its own, such as a hose or a ray.")
            .clicked()
        {
            change = Some(Change::Add(true));
        }
        if ui
            .add_enabled(pieces.len() > 1, egui::Button::new("Remove piece"))
            .on_hover_text("Takes away the piece being shaped.")
            .on_disabled_hover_text("A lamp keeps at least one piece.")
            .clicked()
        {
            change = Some(Change::Remove);
        }
    });
    ui.add_space(8.0);
    change
}

impl App {
    /// The kind of the widget being shaped, when it is its `points` that
    /// are.
    fn shaped_kind(&self) -> Option<&Kind> {
        let c = self.curve.as_ref().filter(|c| c.field == "points")?;
        Some(&self.preview.tree.as_ref()?.get(c.node)?.kind)
    }

    /// The pieces of the lamp being shaped and which of them is, or `None`
    /// when the shape is one row of points.
    pub(super) fn curve_pieces(&self) -> Option<(Vec<Piece>, usize)> {
        let pieces = of(self.shaped_kind()?);
        // Undo may have taken the piece away.
        let at = self.curve.as_ref()?.piece.min(pieces.len().checked_sub(1)?);
        Some((pieces, at))
    }

    /// The fewest points the row being shaped can be left with.
    pub(super) fn curve_least(&self) -> usize {
        if let Some((pieces, at)) = self.curve_pieces() {
            return if pieces[at].width.is_some() { 2 } else { 3 };
        }
        let Some(c) = self.curve.as_ref() else {
            return 1;
        };
        // A bank's edge is a line, which needs two points to be one.
        if super::edges::is_edge(c.field) {
            return 2;
        }
        let node = self.preview.tree.as_ref().and_then(|t| t.get(c.node));
        node.map_or(1, |n| Shape::least(&n.kind))
    }

    /// The scene text for the pieces with `points` in place of those of the
    /// one being shaped, or `None` when the shape is one row of points.
    pub(super) fn pieces_text(&self, points: &[Point]) -> Option<String> {
        let (mut pieces, at) = self.curve_pieces()?;
        pieces[at].points = points.to_vec();
        Some(text(&pieces))
    }

    /// Shape piece `at` from here on.
    pub(super) fn pick_piece(&mut self, at: usize) {
        if let Some(c) = self.curve.as_mut() {
            c.piece = at;
            c.pick(None);
            c.drag = None;
        }
    }

    /// Do what the pane's list of pieces asked for.
    pub(super) fn change_pieces(&mut self, change: Change) {
        let Some(kind) = self.shaped_kind() else {
            return;
        };
        let mut pieces = all(kind);
        let cut = outline_of(kind).is_some_and(|o| o.is_cut());
        let stroke = match kind {
            Kind::Led { print, .. } => print.stroke,
            _ => 1,
        };
        let now = self.curve.as_ref().map_or(0, |c| c.piece);
        let now = now.min(pieces.len() - 1);
        let mut held = None;
        match change {
            Change::Pick(at) => return self.pick_piece(at),
            Change::Add(line) => {
                // Outlines come before lines, as they are read back.
                let at = if line {
                    pieces.len()
                } else {
                    pieces.iter().take_while(|p| p.width.is_none()).count()
                };
                let piece = if line {
                    Piece {
                        points: DASH.to_vec(),
                        width: Some(stroke),
                    }
                } else {
                    Piece {
                        points: SQUARE.to_vec(),
                        width: None,
                    }
                };
                if pieces.len() == 1 && cut {
                    self.status =
                        "Corners are rounded only on a lamp with one outline, so they are now sharp."
                            .into();
                }
                pieces.insert(at, piece);
                self.pick_piece(at);
            }
            Change::Remove if pieces.len() > 1 => {
                pieces.remove(now);
                self.pick_piece(now.saturating_sub(1));
            }
            Change::Remove => return,
            Change::Width(width, g) => {
                pieces[now].width = Some(width);
                held = g;
            }
        }
        self.write_points(&text(&pieces), held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaping(points: &str) -> App {
        let source = format!(
            r##"{{"width":400,"height":400,"root":{{"type":"panel","rect":[0,0,400,400],"name":"root","children":[
{{"type":"led","rect":[100,100,200,200],"name":"lamp"{points}}}]}}}}"##
        );
        let mut a = crate::tests::app(&source, "lamp");
        let id = a.selected.unwrap();
        let (shape, field) = {
            let kind = &a.preview.tree.as_ref().unwrap().get(id).unwrap().kind;
            Shape::of(kind).expect("a lamp has an outline")
        };
        a.start_curve(id, shape, field);
        a
    }

    fn pieces_of(a: &App) -> Vec<Piece> {
        all(a.shaped_kind().unwrap())
    }

    const TWO: &str = r#","points":[[[0,0],[0.4,0],[0.4,0.4]],[[0.6,0.6],[1,0.6],[1,1],[0.6,1]],{"line":[[0,1],[0.4,0.6]],"width":5}]"#;

    #[test]
    fn a_second_outline_is_added_shaped_and_taken_away_again() {
        let mut a = shaping(r#","points":[[0,0],[1,0],[0.5,1]]"#);
        assert!(a.curve_pieces().is_none(), "one outline is not pieces");
        a.change_pieces(Change::Add(false));
        assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
        assert_eq!(a.curve_handles(), SQUARE, "the new one is being shaped");
        let mut points = a.curve_handles();
        points[0] = (0.25, 0.3);
        let corners = a.curve_corners();
        assert!(corners.is_some(), "it is closed");
        a.write_curve(&points, corners.as_deref(), None);
        let now = pieces_of(&a);
        assert_eq!(now[0].points, [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]);
        assert_eq!(now[1].points[0], (0.25, 0.3));

        a.change_pieces(Change::Remove);
        assert!(a.curve_pieces().is_none());
        assert_eq!(a.curve_handles().len(), 3, "back to the first");
        assert!(
            a.text.contains(r#""points":[[0, 0], [1, 0], [0.5, 1]]"#),
            "{}",
            a.text
        );
        a.change_pieces(Change::Remove);
        assert_eq!(a.curve_handles().len(), 3, "the last piece stays");
    }

    #[test]
    fn a_line_is_open_keeps_two_points_and_has_a_width_of_its_own() {
        let mut a = shaping(TWO);
        assert_eq!(a.curve_least(), 3);
        a.change_pieces(Change::Pick(2));
        assert_eq!((a.curve_least(), a.curve_handles().len()), (2, 2));
        assert!(a.curve_corners().is_none(), "nothing joins its ends");
        a.change_pieces(Change::Width(9, None));
        a.change_pieces(Change::Add(true));
        let now = pieces_of(&a);
        assert_eq!(now.len(), 4);
        assert_eq!((now[2].width, now[3].width), (Some(9), Some(3)));
        assert_eq!(
            now[..2],
            pieces_of(&shaping(TWO))[..2],
            "the rest are untouched"
        );
        // An outline goes in before the lines, where it will be read back.
        a.change_pieces(Change::Add(false));
        assert_eq!(a.curve_handles(), SQUARE);
        assert_eq!(pieces_of(&a)[2].width, None);
    }

    #[test]
    fn undoing_an_added_piece_leaves_one_that_is_still_there() {
        let mut a = shaping(TWO);
        a.change_pieces(Change::Add(true));
        a.undo();
        assert_eq!(a.curve_pieces().unwrap().1, 2);
        assert_eq!(a.curve_handles().len(), 2);
    }

    #[test]
    fn a_plain_lamp_keeps_its_box_as_the_first_piece() {
        let mut a = shaping("");
        a.change_pieces(Change::Add(false));
        assert_eq!(pieces_of(&a)[0].points, super::super::BOX);
        assert!(a.preview.error.is_none());
    }

    #[test]
    fn clicking_another_piece_on_the_canvas_shapes_that_one() {
        let mut a = shaping(TWO);
        let ctx = egui::Context::default();
        // The box is at 100 to 300: the second outline's top edge.
        for pressed in [None, Some(true), Some(false)] {
            let at = egui::pos2(245.0, 220.0);
            let mut events = vec![egui::Event::PointerMoved(at)];
            events.extend(pressed.map(|pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }));
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 400.0),
                )),
                events,
                ..Default::default()
            };
            let view = crate::view::View {
                origin: (0.0, 0.0),
                scale: 1.0,
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| a.curve_overlay(ui, &view));
            });
        }
        assert_eq!(a.curve_pieces().unwrap().1, 1);
        assert_eq!(a.curve_handles().len(), 4);
    }
}
