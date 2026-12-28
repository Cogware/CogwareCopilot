// SPDX-License-Identifier: GPL-3.0-only
//! The Bands rows of the properties pane: the colours up a gauge's scale.
//!
//! Apart from the rest of the pane because bands are a *list*, and the pane
//! above is a column of one row per field. A gauge has as many bands as its
//! instrument has, so the whole list is rewritten whenever any of it changes,
//! the way [`crate::touch_ui`] rewrites a whole `touch` object.

use copilot::Color;
use copilot::widget::{Kind, Zone};

use crate::canvas::{Gesture, committed, gesture};
use crate::inspect::controls;

/// What the rows asked for, and the gesture it belongs to, so that dragging
/// a band up the scale is one undo step.
pub(crate) type ZoneAsk = (ZoneEdit, Option<Gesture>);

/// What the rows asked for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum ZoneEdit {
    /// Write this `zones` array onto the widget.
    Set(String),
    /// Take the widget's bands off.
    Unset,
}

/// The bands a kind carries, if it is one that has them.
pub(crate) fn zones_of(kind: &Kind) -> Option<&[Zone]> {
    match kind {
        Kind::Bar { zones, .. } | Kind::Arc { zones, .. } | Kind::SegBar { zones, .. } => {
            Some(zones)
        }
        Kind::Sweep(sweep) => Some(&sweep.zones),
        _ => None,
    }
}

/// The gauge's own colour, which a new band starts at.
pub(crate) fn fill_of(kind: &Kind) -> Color {
    match kind {
        Kind::Bar { fill, .. } | Kind::Arc { fill, .. } | Kind::SegBar { fill, .. } => *fill,
        Kind::Sweep(sweep) => sweep.fill,
        _ => Color::WHITE,
    }
}

/// Whether a kind carries a marker at all, since a band's marker colour is
/// only worth offering where there is one to colour.
pub(crate) fn has_cursor(kind: &Kind) -> bool {
    match kind {
        Kind::Arc { cursor, .. } | Kind::SegBar { cursor, .. } => cursor.is_some(),
        _ => false,
    }
}

/// Whether a kind is cut into cells, which is what a band's unlit colour
/// paints: a smooth bar or ring has one track right along it.
pub(crate) fn has_cells(kind: &Kind) -> bool {
    match kind {
        Kind::SegBar { .. } | Kind::Sweep(_) => true,
        Kind::Arc { segments, .. } => *segments > 0,
        _ => false,
    }
}

/// A dark version of a band's colour, which is what its cells nearly always
/// want while they are not lit: the same hue, a quarter as bright.
fn dimmer(c: Color) -> Color {
    Color::rgba(c.r / 4, c.g / 4, c.b / 4, c.a)
}

/// A lighter version of a band's colour, which is what a marker inside it
/// nearly always wants: the same hue, bright enough to pick out.
fn brighter(c: Color) -> Color {
    let up = |v: u8| v.saturating_add((255 - v) / 2);
    Color::rgba(up(c.r), up(c.g), up(c.b), c.a)
}

/// A band's colour as the file writes it.
fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

/// The whole list as the `zones` field's text.
///
/// One band per line, because a gauge's bands read as a scale and a single
/// long line of them does not.
fn to_json(zones: &[Zone]) -> String {
    let mut out = String::from("[\n");
    for z in zones {
        out.push_str(&format!(
            "        {{ \"at\": {}, \"color\": \"{}\"",
            z.at,
            hex(z.color)
        ));
        if let Some(c) = z.cursor {
            out.push_str(&format!(", \"cursor\": \"{}\"", hex(c)));
        }
        if let Some(c) = z.track {
            out.push_str(&format!(", \"track\": \"{}\"", hex(c)));
        }
        out.push_str(" },\n");
    }
    out.push_str("      ]");
    out
}

/// The Bands rows, returning what they asked for.
///
/// `fill` is the gauge's own colour, which a new band starts at; `marked`
/// says the gauge has a reading marker for a band to colour, and `cells`
/// that it has cells for a band to colour while unlit. `scale` is the
/// binding that gives the reading its units, so a band can be put at 6500
/// rpm and not at the fraction of the sweep that happens to be.
pub(crate) fn zone_rows(
    ui: &mut egui::Ui,
    zones: &[Zone],
    fill: Color,
    marked: bool,
    cells: bool,
    scale: Option<&copilot::scene::Binding>,
) -> Option<ZoneAsk> {
    let mut out = None;
    let id = ui.id().with("band-draft");
    let mut state = ui
        .data(|data| data.get_temp::<BandDraft>(id))
        .unwrap_or_else(|| BandDraft::of(zones));
    state.sync(zones);
    let edited = &mut state.edited;
    let mut changed: Option<Option<Gesture>> = None;
    let mut remove = None;

    for (i, z) in edited.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label("From");
                let r = match scale {
                    Some(b) => {
                        let (mut shown, ends, step) = crate::outliner::extras::shown_on(b, z.at);
                        let r = controls::number(
                            ui,
                            &mut shown,
                            f64::from(step),
                            &format!(" {}", b.unit.symbol),
                            Some((f64::from(ends.0), f64::from(ends.1))),
                        );
                        if r.changed() {
                            z.at = b.fraction(shown);
                        }
                        r
                    }
                    None => controls::number(ui, &mut z.at, 0.01, "", None)
                        .on_hover_text("0 is the bottom of the scale and 1 the top."),
                };
                if committed(&r) {
                    changed = Some(gesture(&r));
                }
                if let Some(g) = ui
                    .push_id("fill", |ui| controls::colour(ui, &mut z.color))
                    .inner
                {
                    changed = Some(g);
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Remove this band")
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            if marked || z.cursor.is_some() {
                ui.horizontal(|ui| {
                    let mut on = z.cursor.is_some();
                    if ui
                        .checkbox(&mut on, "Marker")
                        .on_hover_text("Give the reading marker its own colour inside this band.")
                        .changed()
                    {
                        z.cursor = on.then_some(brighter(z.color));
                        changed = Some(None);
                    }
                    if let Some(color) = z.cursor.as_mut()
                        && let Some(g) =
                            ui.push_id("marker", |ui| controls::colour(ui, color)).inner
                    {
                        changed = Some(g);
                    }
                });
            }
            if cells || z.track.is_some() {
                ui.horizontal(|ui| {
                    let mut on = z.track.is_some();
                    if ui
                        .checkbox(&mut on, "Unlit")
                        .on_hover_text(
                            "Give the cells in this band their own colour while they are not \
                             lit. Without it they are the gauge's unlit colour.",
                        )
                        .changed()
                    {
                        z.track = on.then_some(dimmer(z.color));
                        changed = Some(None);
                    }
                    if let Some(color) = z.track.as_mut()
                        && let Some(g) = ui.push_id("unlit", |ui| controls::colour(ui, color)).inner
                    {
                        changed = Some(g);
                    }
                });
            }
        });
    }
    if edited
        .iter()
        .enumerate()
        .any(|(i, z)| edited[..i].iter().any(|earlier| earlier.at == z.at))
    {
        ui.weak("Two bands start at the same place; the later one is drawn.");
    }

    ui.horizontal(|ui| {
        if ui
            .button("Add band")
            .on_hover_text("Starts at the top of the scale, in the gauge's own colour.")
            .clicked()
        {
            edited.push(Zone {
                at: 1.0,
                color: fill,
                cursor: None,
                track: None,
            });
            changed = Some(None);
        }
        if !zones.is_empty() && ui.button("Remove all").clicked() {
            out = Some((ZoneEdit::Unset, None));
        }
    });

    if let Some(i) = remove {
        edited.remove(i);
        changed = Some(None);
    }
    if let (None, Some(g)) = (&out, changed) {
        // Held in the order they are written so the file reads up the scale,
        // which is also the order the builder wants them in.
        let mut sorted = edited.clone();
        sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
        state.source = to_json(&sorted);
        out = Some((
            if edited.is_empty() {
                ZoneEdit::Unset
            } else {
                ZoneEdit::Set(state.source.clone())
            },
            g,
        ));
    }
    if matches!(out, Some((ZoneEdit::Unset, _))) {
        state = BandDraft::of(&[]);
    }
    ui.data_mut(|data| data.insert_temp(id, state));
    out
}

/// The rows' state between frames: the bands as edited, and the saved list
/// they were taken from.
#[derive(Clone)]
struct BandDraft {
    source: String,
    edited: Vec<Zone>,
}

impl BandDraft {
    fn of(zones: &[Zone]) -> Self {
        Self {
            source: to_json(zones),
            edited: zones.to_vec(),
        }
    }

    fn sync(&mut self, zones: &[Zone]) {
        if to_json(zones) != self.source {
            *self = Self::of(zones);
        }
    }
}

#[cfg(test)]
mod interaction_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_is_written_as_the_file_spells_one() {
        let z = [Zone {
            at: 0.75,
            color: Color::rgba(255, 0, 0, 255),
            cursor: None,
            track: None,
        }];
        let text = to_json(&z);
        assert!(text.contains(r#""at": 0.75"#), "{text}");
        assert!(text.contains(r##""color": "#ff0000ff""##), "{text}");
    }

    #[test]
    fn the_list_round_trips_through_the_scene_builder() {
        // What the rows write has to be what the builder reads, or the pane
        // and the file disagree the moment anything is dragged.
        let z = [
            Zone {
                at: 0.0,
                color: Color::rgb(248, 81, 73),
                cursor: Some(Color::rgb(255, 170, 165)),
                track: None,
            },
            Zone {
                at: 0.6,
                color: Color::rgb(63, 185, 80),
                cursor: None,
                track: Some(Color::rgb(15, 46, 20)),
            },
        ];
        let src = format!(
            r#"{{"width":10,"height":10,"root":{{"type":"bar","rect":[0,0,10,10],
               "zones":{}}}}}"#,
            to_json(&z)
        );
        let doc = copilot::scene::parse(&src).expect("the rows wrote valid json");
        let tree = copilot::scene::build(&doc).expect("and a scene that builds");
        let root = tree.get(copilot::widget::ROOT).unwrap().children[0];
        let back = zones_of(&tree.get(root).unwrap().kind).expect("a banded gauge");
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].at, 0.0);
        assert_eq!(back[1].color, Color::rgb(63, 185, 80));
        assert_eq!(back[0].cursor, Some(Color::rgb(255, 170, 165)));
        assert_eq!(
            (back[0].track, back[1].track),
            (None, Some(Color::rgb(15, 46, 20)))
        );
    }

    #[test]
    fn a_bands_unlit_colour_is_offered_only_where_there_are_cells() {
        let kind = |widget: &str| {
            let src =
                format!(r#"{{"width":10,"height":10,"root":{{"rect":[0,0,10,10],{widget}}}}}"#);
            let doc = copilot::scene::parse(&src).unwrap();
            let tree = copilot::scene::build(&doc).unwrap();
            let root = tree.get(copilot::widget::ROOT).unwrap().children[0];
            tree.get(root).unwrap().kind.clone()
        };
        assert!(has_cells(&kind(r#""type":"segbar""#)));
        assert!(has_cells(&kind(r#""type":"sweep","points":[[0,1],[1,0]]"#)));
        assert!(has_cells(&kind(r#""type":"arc","segments":12"#)));
        assert!(!has_cells(&kind(r#""type":"arc""#)));
        assert!(!has_cells(&kind(r#""type":"bar""#)));
        assert_eq!(dimmer(Color::rgb(200, 100, 40)), Color::rgb(50, 25, 10));
    }

    #[test]
    fn only_the_gauges_have_bands() {
        assert!(
            zones_of(&Kind::Panel {
                background: Color::WHITE
            })
            .is_none()
        );
    }
}
