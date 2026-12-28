// SPDX-License-Identifier: GPL-3.0-only
//! Repeating a widget in a row: the numerals round a scale, a line of
//! lamps, a column of captions, each a fixed step from the last.

use copilot::scene::{Step, edit, insert, locate, parse};

use crate::App;
use crate::ops::{doc_path, node_at};

/// What the Repeat window holds while it is open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Repeat {
    /// How many copies to add.
    pub(crate) copies: u32,
    /// How far each copy is from the one before, across and down.
    pub(crate) step: (i32, i32),
    /// Whether text counts up along the row.
    pub(crate) number: bool,
    /// The number the original takes, and how much each copy adds.
    pub(crate) count: (f32, f32),
}

/// One widget's text moved by `(dx, dy)`, with its `text` replaced when
/// `label` is given and it has one.
fn moved(widget: &str, (dx, dy): (i64, i64), label: Option<&str>) -> Option<String> {
    let value = parse(widget).ok()?;
    let rect: Vec<i64> = value
        .get("rect")?
        .as_array()?
        .iter()
        .filter_map(copilot::scene::Value::as_i64)
        .collect();
    let [x, y, w, h] = rect[..] else { return None };
    let at = format!("[{}, {}, {w}, {h}]", x + dx, y + dy);
    let out = edit::set(widget, &[], "rect", &at)?;
    match label.filter(|_| value.get("text").is_some()) {
        Some(label) => edit::set(&out, &[], "text", &format!("\"{label}\"")),
        None => Some(out),
    }
}

/// A count as it is printed: whole when it is whole.
fn figure(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

impl App {
    /// Open the Repeat window, stepping by the selection's own width and a
    /// gap, which is the row most often wanted.
    pub(crate) fn open_repeat(&mut self) {
        let size = self
            .selected
            .and_then(|id| self.preview.tree.as_ref()?.get(id).map(|n| n.rect.size));
        let Some(size) = size else {
            self.status = "Select a widget first".into();
            return;
        };
        self.tools.repeat = Some(Repeat {
            copies: 4,
            step: (size.w as i32 + self.grid.max(10), 0),
            number: false,
            count: (0.0, 1.0),
        });
    }

    /// Add the copies `r` asks for after each selected widget, and select
    /// the whole row so it can be moved or spaced as one.
    pub(crate) fn repeat_selected(&mut self, r: Repeat) {
        let paths = self.top_paths();
        if paths.is_empty() || r.copies == 0 {
            self.status = "Select a widget first".into();
            return;
        }
        self.checkpoint();
        let mut text = self.text.clone();
        let mut row = Vec::new();
        // Last first, so a copy never shifts an original still to be read.
        for p in paths.iter().rev() {
            let Some((last, parents)) = p.split_last() else {
                continue;
            };
            let at = doc_path(p);
            let Some(original) = locate(&text, &at)
                .and_then(|span| text.get(span.start..span.end))
                .map(str::to_owned)
            else {
                continue;
            };
            let mut slot = doc_path(parents);
            slot.push(Step::Key("children"));
            // Furthest first, each put straight after the original, so the
            // nearest copy ends up next to it in the drawing order.
            for k in (1..=r.copies).rev() {
                let label = r.number.then(|| figure(r.count.0 + r.count.1 * k as f32));
                let by = (
                    i64::from(r.step.0) * i64::from(k),
                    i64::from(r.step.1) * i64::from(k),
                );
                if let Some(t) = moved(&original, by, label.as_deref())
                    .and_then(|copy| insert(&text, &slot, last + 1, &copy))
                {
                    text = t;
                }
            }
            if r.number
                && let Some(t) = moved(&original, (0, 0), Some(&figure(r.count.0)))
                    .and_then(|first| copilot::scene::replace(&text, &at, &first))
            {
                text = t;
            }
            let before = paths
                .iter()
                .filter(|q| {
                    q.split_last()
                        .is_some_and(|(i, up)| up == parents && i < last)
                })
                .count();
            for k in 0..=r.copies as usize {
                let mut member = parents.to_vec();
                member.push(last + before * r.copies as usize + k);
                row.push(member);
            }
        }
        self.text = text;
        self.dirty = true;
        self.reload();
        let ids = self
            .preview
            .tree
            .as_ref()
            .map(|t| row.iter().filter_map(|p| node_at(t, p)).collect())
            .unwrap_or_default();
        self.select_many(ids);
        self.status = format!("Added {} in a row", r.copies);
    }

    /// The Repeat window.
    pub(crate) fn repeat_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.tools.repeat else {
            return;
        };
        let (mut open, mut apply) = (true, false);
        egui::Window::new("Repeat")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Copies of what is selected, each a fixed step from the last.");
                egui::Grid::new("repeat").num_columns(2).show(ui, |ui| {
                    ui.label("Copies");
                    ui.add(egui::DragValue::new(&mut r.copies).range(1..=200));
                    ui.end_row();
                    ui.label("Step across");
                    ui.add(egui::DragValue::new(&mut r.step.0).suffix(" px"))
                        .on_hover_text("From one left edge to the next. Negative goes left.");
                    ui.end_row();
                    ui.label("Step down");
                    ui.add(egui::DragValue::new(&mut r.step.1).suffix(" px"))
                        .on_hover_text("From one top edge to the next. Negative goes up.");
                    ui.end_row();
                    ui.label("Number them");
                    ui.checkbox(&mut r.number, "")
                        .on_hover_text("Text counts up along the row: 0, 1, 2… round a scale.");
                    ui.end_row();
                    if r.number {
                        ui.label("Counting from");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut r.count.0));
                            ui.label("in steps of");
                            ui.add(egui::DragValue::new(&mut r.count.1));
                        });
                        ui.end_row();
                    }
                });
                apply = ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("Repeat"))
                    .on_disabled_hover_text("Select a widget first.")
                    .clicked();
            });
        self.tools.repeat = open.then_some(r);
        if apply {
            self.repeat_selected(r);
            self.tools.repeat = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"{"width":400,"height":100,"root":{"type":"panel","rect":[0,0,400,100],"name":"root","children":[
{"type":"label","rect":[10,10,20,12],"name":"n","text":"0"},
{"type":"bar","rect":[10,60,20,12],"name":"after"}]}}"##;

    fn row(a: &App) -> Vec<(i32, String)> {
        let tree = a.preview.tree.as_ref().unwrap();
        a.members()
            .iter()
            .map(|id| {
                let n = tree.get(*id).unwrap();
                let text = match &n.kind {
                    copilot::widget::Kind::Label { text, .. } => text.clone(),
                    _ => String::new(),
                };
                (n.rect.left(), text)
            })
            .collect()
    }

    #[test]
    fn copies_step_along_and_count_up_and_the_row_is_selected() {
        let mut a = crate::tests::app(SCENE, "n");
        a.repeat_selected(Repeat {
            copies: 3,
            step: (30, 0),
            number: true,
            count: (2.0, 2.0),
        });
        assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
        let mut got = row(&a);
        got.sort();
        let want: Vec<(i32, String)> = [(10, "2"), (40, "4"), (70, "6"), (100, "8")]
            .map(|(x, t)| (x, t.to_string()))
            .into();
        assert_eq!(got, want);
        // What came after the original in the drawing order still does.
        let tree = a.preview.tree.as_ref().unwrap();
        let root = tree.get(a.doc_root().unwrap()).unwrap();
        assert_eq!(tree.find("after"), root.children.last().copied());
        a.undo();
        assert_eq!(a.text, SCENE);
    }

    #[test]
    fn unnumbered_copies_keep_their_text() {
        let mut a = crate::tests::app(SCENE, "n");
        a.repeat_selected(Repeat {
            copies: 2,
            step: (0, 15),
            number: false,
            count: (0.0, 1.0),
        });
        assert!(row(&a).iter().all(|(x, t)| *x == 10 && t == "0"));
        assert_eq!(row(&a).len(), 3);
    }
}
