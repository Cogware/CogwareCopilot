// SPDX-License-Identifier: GPL-3.0-only
//! The rows only a ruler has: its font, the bar it graduates, and the marks
//! it carries at places of their own.
//!
//! The marks are a list, so the whole of it is rewritten when any of it
//! changes, the way a gauge's colour bands are.

use copilot::Rect;
use copilot::widget::ruler::{Mark, Ruler, TextSide};

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::controls;

/// What the rows asked for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum RulerEdit {
    /// Write this text to a field of the ruler.
    Set(&'static str, String, Option<Gesture>),
    /// Take a field off the ruler.
    Unset(&'static str),
    /// Graduate the bar of this name, in a box that has room for the marks.
    Follow(String, Rect),
}

/// A bar a ruler could graduate: its name, and its box on the display.
pub(crate) type Bar = (String, Rect);

/// How far past the bar a ruler's box reaches on every side when it is
/// fitted round one, beyond the marks themselves: room for a number.
const NUMBER_ROOM: u32 = 48;

/// The box a ruler needs to show its marks on either side of `bar`, as a
/// rect in the ruler's own parent, given where the ruler is now.
fn fitted(ruler: &Ruler, bar: Rect, now: Rect, own: Rect) -> Rect {
    let reach = ruler.offset + ruler.length * 2 + ruler.label_gap + NUMBER_ROOM;
    let all = bar.inset(-(reach as i32));
    // The ruler's place is written in its parent's coordinates, which are
    // the display's moved by however far its own two boxes differ.
    all.translate(now.left() - own.left(), now.top() - own.top())
}

/// A colour as the file writes it.
fn hex(c: copilot::Color) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

/// The whole list as the `marks` field's text, one mark to a line.
pub(crate) fn to_json(marks: &[Mark]) -> String {
    let mut out = String::from("[\n");
    for (i, m) in marks.iter().enumerate() {
        out.push_str(&format!("        {{ \"at\": {}", m.value));
        if !m.text.is_empty() {
            let text = crate::inspect::Value::Text(m.text.clone()).to_scene();
            out.push_str(&format!(", \"text\": {text}"));
        }
        if let Some(c) = m.color {
            out.push_str(&format!(", \"color\": \"{}\"", hex(c)));
        }
        if let Some(length) = m.length {
            out.push_str(&format!(", \"length\": {length}"));
        }
        if let Some(c) = m.text_color {
            out.push_str(&format!(", \"text_color\": \"{}\"", hex(c)));
        }
        if let Some(side) = m.text_side {
            out.push_str(&format!(", \"text_side\": \"{}\"", side.name()));
        }
        if let Some((along, across)) = m.text_shift {
            out.push_str(&format!(", \"text_shift\": [{along}, {across}]"));
        }
        out.push_str(if i + 1 < marks.len() { " },\n" } else { " }\n" });
    }
    out.push_str("      ]");
    out
}

/// What the editor calls each place a mark's text can be printed.
const SIDES: [(TextSide, &str); 3] = [
    (TextSide::End, "Past the end"),
    (TextSide::Before, "Before the mark"),
    (TextSide::After, "After the mark"),
];

fn side_name(side: TextSide) -> &'static str {
    SIDES
        .iter()
        .find(|(s, _)| *s == side)
        .map_or("Past the end", |(_, name)| name)
}

/// The two numbers of a text shift, and whether either was committed.
fn shift_numbers(ui: &mut egui::Ui, shift: &mut (i32, i32)) -> Option<Option<Gesture>> {
    let mut changed = None;
    let along = controls::number(ui, &mut shift.0, 1.0, " along", None)
        .on_hover_text("Pixels towards the far end of the scale. Negative moves it back.");
    if committed(&along) {
        changed = Some(gesture(&along));
    }
    let out = controls::number(ui, &mut shift.1, 1.0, " out", None)
        .on_hover_text("Pixels away from the scale. Negative brings it back over the mark.");
    if committed(&out) {
        changed = Some(gesture(&out));
    }
    changed
}

/// The second line of a mark that has text: the text's own colour, side
/// and shift, each the ruler's until it is given one.
fn text_row(ui: &mut egui::Ui, mark: &mut Mark, ruler: &Ruler) -> Option<Option<Gesture>> {
    let mut changed = None;
    // Two lines: with a colour and a shift both showing, one is wider than
    // the pane.
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        let mut own_colour = mark.text_color.is_some();
        if ui
            .checkbox(&mut own_colour, "Text colour")
            .on_hover_text(
                "Give this text a colour of its own. Otherwise it is the mark's own colour \
                 if it has one, and the ruler's number colour if not.\nScene field: text_color",
            )
            .changed()
        {
            mark.text_color = own_colour.then_some(mark.color.unwrap_or(ruler.label_color));
            changed = Some(None);
        }
        if let Some(color) = mark.text_color.as_mut()
            && let Some(g) = controls::colour(ui, color)
        {
            changed = Some(g);
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        let ruler_side = format!("Ruler's ({})", side_name(ruler.text_side));
        let shown = match mark.text_side {
            Some(side) => side_name(side),
            None => ruler_side.as_str(),
        };
        let mut side = mark.text_side;
        egui::ComboBox::from_id_salt("mark-text-side")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut side, None, ruler_side.as_str());
                for (s, name) in SIDES {
                    ui.selectable_value(&mut side, Some(s), name);
                }
            })
            .response
            .on_hover_text("Where this text is printed.\nScene field: text_side");
        if side != mark.text_side {
            mark.text_side = side;
            changed = Some(None);
        }
        let mut moved = mark.text_shift.is_some();
        if ui
            .checkbox(&mut moved, "Move")
            .on_hover_text(
                "Move this text from where it would be printed, by its own amount rather \
                 than the ruler's.\nScene field: text_shift",
            )
            .changed()
        {
            mark.text_shift = moved.then_some(ruler.text_shift);
            changed = Some(None);
        }
        if let Some(shift) = mark.text_shift.as_mut()
            && let Some(g) = shift_numbers(ui, shift)
        {
            changed = Some(g);
        }
    });
    changed
}

/// The rows for where every mark's text goes unless the mark says
/// otherwise.
fn text_defaults(ui: &mut egui::Ui, ruler: &Ruler) -> Option<RulerEdit> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.label("Mark text goes").on_hover_text(
            "Where a mark's text is printed: past the mark's end and centred on it, or \
             beside it and level with it. A mark can have its own.\nScene field: text_side",
        );
        let mut side = ruler.text_side;
        egui::ComboBox::from_id_salt("ruler-text-side")
            .selected_text(side_name(side))
            .show_ui(ui, |ui| {
                for (s, name) in SIDES {
                    ui.selectable_value(&mut side, s, name);
                }
            });
        if side != ruler.text_side {
            out = Some(match side {
                TextSide::End => RulerEdit::Unset("text_side"),
                other => RulerEdit::Set("text_side", format!("\"{}\"", other.name()), None),
            });
        }
    });
    ui.horizontal(|ui| {
        ui.label("Move mark text").on_hover_text(
            "Moves every mark's text from where it would be printed. A mark can have its \
             own.\nScene field: text_shift",
        );
        let mut shift = ruler.text_shift;
        if let Some(g) = shift_numbers(ui, &mut shift) {
            out = Some(if shift == (0, 0) {
                RulerEdit::Unset("text_shift")
            } else {
                RulerEdit::Set("text_shift", format!("[{}, {}]", shift.0, shift.1), g)
            });
        }
    });
    out
}

/// Draw the rows and return at most one thing they asked for.
///
/// `bars` are the named bars of the scene; `now` and `own` are the ruler's
/// box as its `rect` has it and as it lies on the display.
pub(crate) fn rows(
    ui: &mut egui::Ui,
    ruler: &Ruler,
    bars: &[Bar],
    fonts: &[String],
    now: Rect,
    own: Rect,
) -> Option<RulerEdit> {
    let mut out = None;
    if let Some(font) = super::extras::font_row(ui, ruler.font, fonts) {
        out = Some(match font {
            Some(name) => RulerEdit::Set("font", name, None),
            None => RulerEdit::Unset("font"),
        });
    }

    let none = "None";
    let current = ruler.follows.as_deref().unwrap_or(none);
    let mut picked = current.to_string();
    ui.horizontal(|ui| {
        ui.label("Graduates").on_hover_text(
            "The bar this ruler belongs to. Its marks are then placed by the bar's own scale \
             and stand on the bar's edge, so the two cannot drift apart. Only bars with a name \
             are listed.\nScene field: follows",
        );
        egui::ComboBox::from_id_salt("ruler-follows")
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut picked, none.to_string(), none);
                for (name, _) in bars {
                    ui.selectable_value(&mut picked, name.clone(), name);
                }
            });
    });
    if picked != current {
        out = Some(match bars.iter().find(|(name, _)| *name == picked) {
            Some((name, bar)) => RulerEdit::Follow(name.clone(), fitted(ruler, *bar, now, own)),
            None => RulerEdit::Unset("follows"),
        });
    }
    if bars.is_empty() && ruler.follows.is_none() {
        ui.weak("Give a bar a name to list it here.");
    }
    if let Some((_, bar)) = bars
        .iter()
        .find(|(name, _)| Some(name.as_str()) == ruler.follows.as_deref())
    {
        ui.horizontal(|ui| {
            ui.weak("Marks show only inside this ruler's box.");
            if ui
                .small_button("Fit box to the bar")
                .on_hover_text("Resize this ruler to cover the bar with room for marks all round.")
                .clicked()
            {
                let r = fitted(ruler, *bar, now, own);
                let rect = format!("[{}, {}, {}, {}]", r.left(), r.top(), r.size.w, r.size.h);
                out = Some(RulerEdit::Set("rect", rect, None));
            }
        });
    }

    ui.add_space(4.0);
    ui.label("Marks").on_hover_text(
        "Marks at values of your choosing, each with text of its own. A value is in what \
         the scale counts: the bar's own units beside a bar, where it may also be a little \
         past either end of the bar.\nScene field: marks",
    );
    let mut edited = ruler.marks.clone();
    let mut changed: Option<Option<Gesture>> = None;
    let mut remove = None;
    for (i, mark) in edited.iter_mut().enumerate() {
        ui.push_id(("mark", i), |ui| {
            ui.horizontal(|ui| {
                ui.label("At");
                let r = controls::number(ui, &mut mark.value, 1.0, "", None);
                if committed(&r) {
                    changed = Some(gesture(&r));
                }
                let r = ui.add(
                    egui::TextEdit::singleline(&mut mark.text)
                        .hint_text("Text")
                        .desired_width(64.0),
                );
                if committed(&r) {
                    changed = Some(gesture(&r));
                }
                let mut length = mark.length.unwrap_or(0);
                let r = controls::number(ui, &mut length, 1.0, " px", None)
                    .on_hover_text("How long this mark is. 0 is a major tick's length.");
                if committed(&r) {
                    mark.length = (length > 0).then_some(length);
                    changed = Some(gesture(&r));
                }
                let mut own_colour = mark.color.is_some();
                if ui
                    .checkbox(&mut own_colour, "")
                    .on_hover_text("Give this mark a colour of its own.")
                    .changed()
                {
                    mark.color = own_colour.then_some(ruler.major_color);
                    changed = Some(None);
                }
                if let Some(color) = mark.color.as_mut()
                    && let Some(g) = controls::colour(ui, color)
                {
                    changed = Some(g);
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Remove this mark")
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            if !mark.text.is_empty()
                && let Some(g) = text_row(ui, mark, ruler)
            {
                changed = Some(g);
            }
        });
    }
    ui.horizontal(|ui| {
        if ui
            .button("Add mark")
            .on_hover_text("Starts at the end of the scale, or one step past the last mark.")
            .clicked()
        {
            edited.push(Mark {
                value: next_value(ruler),
                ..Mark::default()
            });
            changed = Some(None);
        }
        if !ruler.marks.is_empty() && ui.button("Remove all").clicked() {
            out = Some(RulerEdit::Unset("marks"));
        }
    });
    if let Some(i) = remove {
        edited.remove(i);
        changed = Some(None);
    }
    if !ruler.marks.is_empty()
        && let Some(edit) = text_defaults(ui, ruler)
    {
        out = Some(edit);
    }
    if let (None, Some(g)) = (&out, changed) {
        out = Some(if edited.is_empty() {
            RulerEdit::Unset("marks")
        } else {
            RulerEdit::Set("marks", to_json(&edited), g)
        });
    }
    out
}

/// Where a new mark starts: as far past the last one as that is past the one
/// before it, or at the start of the scale when there is nothing to go by.
fn next_value(ruler: &Ruler) -> f32 {
    match ruler.marks[..] {
        [.., ref a, ref b] => b.value + (b.value - a.value),
        [ref only] => only.value,
        [] => ruler.stops.first().map_or(0.0, |s| s.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruler(extra: &str) -> Ruler {
        let source = format!(
            r##"{{"width":90,"height":90,"root":{{"type":"ruler","rect":[0,0,90,90]{extra}}}}}"##
        );
        let tree = copilot::scene::build(&copilot::scene::parse(&source).unwrap()).unwrap();
        let id = tree.get(copilot::widget::ROOT).unwrap().children[0];
        match &tree.get(id).unwrap().kind {
            copilot::widget::Kind::Ruler(r) => (**r).clone(),
            other => panic!("expected a ruler, got {other:?}"),
        }
    }

    #[test]
    fn the_list_round_trips_through_the_scene_builder() {
        let marks = vec![
            Mark {
                value: 500.0,
                text: "0.5 \"x\"".into(),
                text_color: Some(copilot::Color::rgb(0, 255, 0)),
                text_side: Some(TextSide::Before),
                text_shift: Some((-3, 4)),
                ..Mark::default()
            },
            Mark {
                value: 6000.0,
                text: String::new(),
                color: Some(copilot::Color::rgb(255, 0, 0)),
                length: Some(9),
                ..Mark::default()
            },
        ];
        let back = ruler(&format!(r#","marks":{}"#, to_json(&marks)));
        assert_eq!(back.marks, marks);
    }

    #[test]
    fn a_new_mark_carries_on_at_the_step_of_the_last_two() {
        assert_eq!(next_value(&ruler("")), 0.0);
        assert_eq!(
            next_value(&ruler(r#","label_from":20,"label_to":90"#)),
            20.0
        );
        let two = ruler(r#","marks":[{"at":10},{"at":30}]"#);
        assert_eq!(next_value(&two), 50.0);
    }

    #[test]
    fn a_fitted_box_covers_the_bar_with_room_for_marks_and_is_in_the_parents_terms() {
        let r = ruler(r#","length":10,"offset":4,"label_gap":2"#);
        // On the display the ruler is 100 right and 50 down of where its
        // own rect says, so its parent is at (100, 50).
        let bar = Rect::new(300, 200, 40, 200);
        let fit = fitted(&r, bar, Rect::new(0, 0, 90, 90), Rect::new(100, 50, 90, 90));
        let reach = 4 + 20 + 2 + NUMBER_ROOM as i32;
        assert_eq!(
            fit,
            Rect::new(
                200 - reach,
                150 - reach,
                40 + 2 * reach as u32,
                200 + 2 * reach as u32
            )
        );
    }
}
