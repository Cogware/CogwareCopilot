// SPDX-License-Identifier: GPL-3.0-only
//! Lining widgets up: against their parent, the display or each other, and
//! spacing or sizing several alike.

use copilot::Rect;
use copilot::widget::NodeId;

use crate::App;
use crate::menu::{Command, item};
use crate::place::{Placement, place};

mod repeat;
mod strip;

/// What a widget is placed against.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Within {
    /// The widget that holds it.
    Parent,
    /// The whole display, wherever the widget is nested.
    Display,
    /// The widget selected last, which the rest of the selection moves to.
    Selection,
}

/// What the arranging tools remember between presses.
#[derive(Default)]
pub(crate) struct Tools {
    /// The scaling drag in progress, when a handle is scaling rather than
    /// resizing.
    pub(crate) scaling: Option<crate::canvas::scale::Scaling>,
    /// The percentage typed into the Scale window, while it is open.
    pub(crate) scale_window: Option<u32>,
    /// What the arranging row lines things up against, once chosen there.
    pub(crate) align_to: Option<Within>,
    /// The Repeat window's settings, while it is open.
    pub(crate) repeat: Option<repeat::Repeat>,
    /// The width and height taken by Copy size.
    pub(crate) size_clip: Option<copilot::Size>,
}

/// The smallest rectangle holding all of `rects`.
pub(crate) fn bounds(rects: &[Rect]) -> Option<Rect> {
    let left = rects.iter().map(|r| r.left()).min()?;
    let top = rects.iter().map(|r| r.top()).min()?;
    let right = rects.iter().map(|r| r.right()).max()?;
    let bottom = rects.iter().map(|r| r.bottom()).max()?;
    Some(Rect::new(
        left,
        top,
        (right - left).max(0) as u32,
        (bottom - top).max(0) as u32,
    ))
}

/// `rect` placed `how` against `target`, both in the same coordinates.
fn placed_in(rect: Rect, target: Rect, how: Placement) -> Rect {
    let local = Rect::new(
        rect.left() - target.left(),
        rect.top() - target.top(),
        rect.size.w,
        rect.size.h,
    );
    let out = place(local, target.size, how);
    Rect::new(
        out.left() + target.left(),
        out.top() + target.top(),
        out.size.w,
        out.size.h,
    )
}

/// `rects` with the gaps between them made equal along one axis, the two
/// outermost staying where they are. Returned in the order given.
pub(crate) fn distributed(rects: &[Rect], vertical: bool) -> Vec<Rect> {
    let start = |r: &Rect| if vertical { r.top() } else { r.left() };
    let extent = |r: &Rect| if vertical { r.size.h } else { r.size.w } as i64;
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by_key(|&i| start(&rects[i]));
    let (Some(&first), Some(&last)) = (order.first(), order.last()) else {
        return rects.to_vec();
    };
    if rects.len() < 3 {
        return rects.to_vec();
    }
    let span =
        i64::from(start(&rects[last])) + extent(&rects[last]) - i64::from(start(&rects[first]));
    let filled: i64 = rects.iter().map(extent).sum();
    let gaps = (rects.len() - 1) as i64;
    let mut out = rects.to_vec();
    for (k, &i) in order.iter().enumerate() {
        // From the exact sum each time, so the rounding never builds up
        // along the row.
        let at = i64::from(start(&rects[first]))
            + (0..k).map(|j| extent(&rects[order[j]])).sum::<i64>()
            + (span - filled) * k as i64 / gaps;
        let r = rects[i];
        out[i] = if vertical {
            Rect::new(r.left(), at as i32, r.size.w, r.size.h)
        } else {
            Rect::new(at as i32, r.top(), r.size.w, r.size.h)
        };
    }
    out
}

impl App {
    /// Each selected widget with where it is on the display and the offset
    /// that turns a display position back into its own `rect`.
    fn placed_members(&self) -> Vec<(NodeId, Rect, (i32, i32))> {
        let Some(tree) = self.preview.tree.as_ref() else {
            return Vec::new();
        };
        self.members()
            .into_iter()
            .filter_map(|id| {
                let (local, abs) = (tree.get(id)?.rect, tree.absolute_rect(id)?);
                Some((
                    id,
                    abs,
                    (abs.left() - local.left(), abs.top() - local.top()),
                ))
            })
            .collect()
    }

    /// Write display positions back as each widget's own `rect`.
    fn write_placed(&mut self, moved: Vec<(NodeId, Rect, (i32, i32))>) {
        let edits = moved
            .into_iter()
            .map(|(id, abs, off)| {
                (
                    id,
                    Rect::new(
                        abs.left() - off.0,
                        abs.top() - off.1,
                        abs.size.w,
                        abs.size.h,
                    ),
                )
            })
            .collect();
        self.edit_rects(edits);
    }

    /// Place the selection `how` against `within`.
    pub(crate) fn arrange_within(&mut self, how: Placement, within: Within) {
        if within == Within::Parent {
            return self.arrange(how);
        }
        let members = self.placed_members();
        let (w, h) = self.preview.scene_size();
        // The primary, not the box round them all: lining three lamps up
        // with a fourth should leave the fourth where it was put.
        let key = self
            .selected
            .and_then(|id| members.iter().find(|m| m.0 == id))
            .map(|m| m.1);
        let target = match within {
            Within::Selection => key,
            _ => Some(Rect::new(0, 0, w, h)),
        };
        let Some(target) = target else { return };
        let moved = members
            .into_iter()
            .map(|(id, abs, off)| (id, placed_in(abs, target, how), off))
            .collect();
        self.write_placed(moved);
    }

    /// Make the gaps between the selected widgets equal along one axis.
    pub(crate) fn distribute(&mut self, vertical: bool) {
        let members = self.placed_members();
        if members.len() < 3 {
            self.status = "Select three or more widgets to distribute.".into();
            return;
        }
        let rects: Vec<Rect> = members.iter().map(|m| m.1).collect();
        let moved = members
            .iter()
            .zip(distributed(&rects, vertical))
            .map(|((id, _, off), abs)| (*id, abs, *off))
            .collect();
        self.write_placed(moved);
    }

    /// Give every selected widget the primary's width, or its height.
    /// Remember the primary's size for [`Self::paste_size`].
    pub(crate) fn copy_size(&mut self) {
        let size = self
            .selected
            .and_then(|id| self.preview.tree.as_ref()?.get(id).map(|n| n.rect.size));
        if let Some(size) = size {
            self.tools.size_clip = Some(size);
            self.status = format!("Copied size {} x {}", size.w, size.h);
        }
    }

    /// Give every selected widget the size last copied, each keeping its
    /// own top-left corner.
    pub(crate) fn paste_size(&mut self) {
        let (Some(size), Some(tree)) = (self.tools.size_clip, self.preview.tree.as_ref()) else {
            self.status = "Copy a widget's size first (Edit > Copy size)".into();
            return;
        };
        let edits = self
            .members()
            .into_iter()
            .filter_map(|id| {
                let r = tree.get(id)?.rect;
                Some((id, Rect::new(r.left(), r.top(), size.w, size.h)))
            })
            .collect();
        self.edit_rects(edits);
    }

    pub(crate) fn match_size(&mut self, height: bool) {
        let Some(size) = self
            .selected
            .and_then(|id| self.preview.tree.as_ref()?.get(id).map(|n| n.rect.size))
        else {
            return;
        };
        let Some(tree) = self.preview.tree.as_ref() else {
            return;
        };
        let edits = self
            .members()
            .into_iter()
            .filter_map(|id| {
                let r = tree.get(id)?.rect;
                Some((
                    id,
                    if height {
                        Rect::new(r.left(), r.top(), r.size.w, size.h)
                    } else {
                        Rect::new(r.left(), r.top(), size.w, r.size.h)
                    },
                ))
            })
            .collect();
        self.edit_rects(edits);
    }
}

/// The six ways of lining up, as a menu lists them.
const ALIGN: [(&str, Placement); 6] = [
    ("Left", Placement::Left),
    ("Centre", Placement::CenterX),
    ("Right", Placement::Right),
    ("Top", Placement::Top),
    ("Middle", Placement::CenterY),
    ("Bottom", Placement::Bottom),
];

/// The Arrange menu. `several` says more than one widget is selected, which
/// is what the selection's own commands need.
pub(crate) fn arrange_menu(ui: &mut egui::Ui, several: bool) -> Option<Command> {
    let mut command = None;
    ui.weak("In parent");
    for (label, shortcut, how) in [
        ("Centre horizontally", "Alt+H", Placement::CenterX),
        ("Centre vertically", "Alt+V", Placement::CenterY),
    ] {
        if item(ui, true, label, shortcut, "") {
            command = Some(Command::Arrange(how, Within::Parent));
        }
    }
    ui.menu_button("Align to edge", |ui| {
        for (label, how) in ALIGN {
            if !matches!(how, Placement::CenterX | Placement::CenterY)
                && item(ui, true, label, "", "")
            {
                command = Some(Command::Arrange(how, Within::Parent));
            }
        }
    });
    for (label, how) in [
        ("Fill width", Placement::FillX),
        ("Fill height", Placement::FillY),
    ] {
        if item(ui, true, label, "", "") {
            command = Some(Command::Arrange(how, Within::Parent));
        }
    }
    ui.separator();
    ui.weak("On display");
    for (label, how) in [
        ("Centre horizontally", Placement::CenterX),
        ("Centre vertically", Placement::CenterY),
    ] {
        if item(
            ui,
            true,
            label,
            "",
            "Against the whole display, however deeply it is nested.",
        ) {
            command = Some(Command::Arrange(how, Within::Display));
        }
    }
    ui.separator();
    ui.weak("With the widget selected last");
    ui.add_enabled_ui(several, |ui| {
        ui.menu_button("Align", |ui| {
            for (label, how) in ALIGN {
                if item(ui, true, label, "", "") {
                    command = Some(Command::Arrange(how, Within::Selection));
                }
            }
        })
        .response
        .on_disabled_hover_text("Select two or more widgets.");
        for (label, vertical) in [("Space evenly across", false), ("Space evenly down", true)] {
            if item(
                ui,
                true,
                label,
                "",
                "Equal gaps between them. The two end ones stay where they are.",
            ) {
                command = Some(Command::Distribute(vertical));
            }
        }
        for (label, height) in [("Same width", false), ("Same height", true)] {
            if item(ui, true, label, "", "As the widget selected last.") {
                command = Some(Command::MatchSize(height));
            }
        }
    });
    command
}

/// How far `rect` sticks out past a display of `size`, as the edge and the
/// pixels over, or `None` when it is all on the glass.
pub(crate) fn overhang(rect: Rect, size: (u32, u32)) -> Option<String> {
    let over: Vec<String> = [
        ("left", -rect.left()),
        ("top", -rect.top()),
        ("right", rect.right() - size.0 as i32),
        ("bottom", rect.bottom() - size.1 as i32),
    ]
    .into_iter()
    .filter(|(_, by)| *by > 0)
    .map(|(edge, by)| format!("{edge} {by} px"))
    .collect();
    (!over.is_empty()).then(|| format!("Past the display edge: {}", over.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distributing_makes_the_gaps_equal_and_leaves_the_ends() {
        let rects = [
            Rect::new(100, 0, 20, 10),
            Rect::new(0, 5, 10, 10),
            Rect::new(13, 9, 30, 10),
            Rect::new(60, 2, 10, 10),
        ];
        let out = distributed(&rects, false);
        // Left to right: 1, 2, 3, 0. Span 120, filled 70: three gaps sharing
        // 50 pixels, each placed from the exact sum so none drifts.
        assert_eq!(out[1].left(), 0);
        assert_eq!(out[2].left(), 26);
        assert_eq!(out[3].left(), 73);
        assert_eq!(out[0].left(), 100);
        // The other axis is nobody's business.
        assert!(out.iter().zip(&rects).all(|(a, b)| a.top() == b.top()));
    }

    #[test]
    fn a_widget_past_the_glass_says_which_edge_and_by_how_much() {
        assert_eq!(
            overhang(Rect::new(2, 626, 2400, 286), (2400, 900)).as_deref(),
            Some("Past the display edge: right 2 px, bottom 12 px")
        );
        assert_eq!(overhang(Rect::new(0, 0, 2400, 900), (2400, 900)), None);
    }

    #[test]
    fn two_widgets_have_only_one_gap_and_stay_put() {
        let rects = [Rect::new(0, 0, 10, 10), Rect::new(50, 0, 10, 10)];
        assert_eq!(distributed(&rects, false), rects);
    }

    #[test]
    fn aligning_to_a_target_works_wherever_the_target_is() {
        let target = Rect::new(100, 50, 200, 100);
        let r = Rect::new(120, 60, 40, 20);
        assert_eq!(placed_in(r, target, Placement::CenterX).left(), 180);
        assert_eq!(placed_in(r, target, Placement::Bottom).top(), 130);
        assert_eq!(placed_in(r, target, Placement::Left).left(), 100);
    }

    const SCENE: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"name":"root","children":[
{"type":"panel","rect":[100,50,200,100],"name":"box","children":[
  {"type":"bar","rect":[10,10,40,20],"name":"inner"}]},
{"type":"bar","rect":[5,5,30,10],"name":"a"},
{"type":"bar","rect":[300,150,50,20],"name":"b"}]}}"##;

    fn rect_of(a: &App, name: &str) -> Rect {
        let tree = a.preview.tree.as_ref().unwrap();
        tree.get(tree.find(name).unwrap()).unwrap().rect
    }

    #[test]
    fn centring_on_the_display_accounts_for_the_parent_it_sits_in() {
        let mut a = crate::tests::app(SCENE, "inner");
        a.arrange_within(Placement::CenterX, Within::Display);
        // The display's middle is 200; the box starts at 100, so 80 inside it.
        assert_eq!(rect_of(&a, "inner").left(), 80);
        a.arrange_within(Placement::CenterX, Within::Parent);
        assert_eq!(rect_of(&a, "inner").left(), 80);
    }

    #[test]
    fn aligning_a_selection_moves_the_rest_to_the_widget_selected_last() {
        let mut a = crate::tests::app(SCENE, "a");
        let b = a.preview.tree.as_ref().unwrap().find("b").unwrap();
        a.extra.push(b);
        let key = rect_of(&a, "a");
        for how in [Placement::Bottom, Placement::Right, Placement::CenterY] {
            a.arrange_within(how, Within::Selection);
            assert_eq!(rect_of(&a, "a"), key, "{how:?} moved the key widget");
        }
        assert_eq!(
            rect_of(&a, "b").top() + rect_of(&a, "b").size.h as i32 / 2,
            key.top() + key.size.h as i32 / 2
        );
    }

    #[test]
    fn a_copied_size_goes_onto_the_selection_without_moving_it() {
        let mut a = crate::tests::app(SCENE, "a");
        a.copy_size();
        let size = rect_of(&a, "a").size;
        let b = a.preview.tree.as_ref().unwrap().find("b").unwrap();
        let was = rect_of(&a, "b");
        a.select(Some(b));
        a.paste_size();
        let now = rect_of(&a, "b");
        assert_eq!(now.size, size);
        assert_eq!((now.left(), now.top()), (was.left(), was.top()));
    }

    #[test]
    fn aligning_a_selection_is_one_undo() {
        let mut a = crate::tests::app(SCENE, "a");
        let b = a.preview.tree.as_ref().unwrap().find("b").unwrap();
        a.extra.push(b);
        let before = a.text.clone();
        a.arrange_within(Placement::Top, Within::Selection);
        assert_eq!((rect_of(&a, "a").top(), rect_of(&a, "b").top()), (5, 5));
        a.match_size(false);
        assert_eq!(rect_of(&a, "b").size.w, rect_of(&a, "a").size.w);
        a.undo();
        a.undo();
        assert_eq!(a.text, before);
    }
}
