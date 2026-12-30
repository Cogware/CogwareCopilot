// SPDX-License-Identifier: GPL-3.0-only
//! Looking a whole cluster over before it goes to the car: every display in
//! every mode, and the rig's wiring, as one list of what is wrong.
//!
//! The scene being edited is checked as it stands on screen; the other modes
//! are read from their files, since those are what an upload would send.

use copilot::gpio::Pins;
use copilot::rig::Rig;
use copilot::widget::{Kind, NodeId};

use crate::App;
use crate::preview::Preview;

mod hold;
mod readout;
mod ruler;
mod shine;

/// One thing worth looking at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Finding {
    /// The display and mode it is in, as indices into the rig; both 0 for a
    /// scene opened on its own.
    pub at: (usize, usize),
    /// Where it is, for a heading: "cluster · sport", or "Rig".
    pub place: String,
    /// The widget, by what the tree calls it and its path in the document.
    pub widget: Option<(String, Vec<usize>)>,
    /// What is wrong, as a sentence.
    pub text: String,
    /// Whether the car would show something wrong, as against a note.
    pub fault: bool,
}

/// What a scene has to say for itself: the widget, the sentence, and whether
/// it is a fault.
type Said = (Option<(String, Vec<usize>)>, String, bool);

/// Everything wrong inside one loaded scene.
pub(crate) fn scene_findings(preview: &Preview) -> Vec<Said> {
    let mut out = Vec::new();
    if let Some(error) = &preview.error {
        out.push((None, format!("Does not load: {error}"), true));
        return out;
    }
    for missing in &preview.missing {
        out.push((None, format!("Missing file: {missing}"), true));
    }
    let Some(tree) = preview.tree.as_ref() else {
        return out;
    };
    let size = preview.scene_size();
    let mut off_glass: Vec<NodeId> = Vec::new();
    let mut names: Vec<(&str, NodeId)> = Vec::new();
    for id in (1..tree.len() as u32).map(NodeId) {
        let Some(node) = tree.get(id) else { continue };
        let widget = || {
            tree.document_path(id)
                .map(|path| (crate::describe_node(node), path))
        };
        // A child of something already reported hangs over for the same
        // reason; saying so again for each would bury the one that matters.
        let inherited = node.parent.is_some_and(|p| off_glass.contains(&p));
        if inherited {
            off_glass.push(id);
        } else if let Some(over) = tree
            .absolute_rect(id)
            .and_then(|r| crate::arrange::overhang(r, size))
        {
            off_glass.push(id);
            out.push((widget(), over, true));
        }
        if moves(&node.kind) && !preview.bindings.iter().any(|b| b.node == id) {
            out.push((
                widget(),
                "No data source, so it never moves.".to_string(),
                false,
            ));
        }
        for said in ruler::finding(tree, id)
            .into_iter()
            .chain(hold::finding(tree, id))
            .chain(readout::finding(tree, id))
            .chain(shine::finding(tree, id))
        {
            out.push((widget(), said, false));
        }
        if let Some(name) = node.name.as_deref() {
            names.push((name, id));
        }
    }
    // What a duplicate that was never moved leaves behind: the same widget
    // twice in one place, of which only the upper one can be seen or picked.
    let placed: Vec<(NodeId, copilot::Rect)> = (1..tree.len() as u32)
        .map(NodeId)
        .filter_map(|id| Some((id, tree.absolute_rect(id)?)))
        .collect();
    for (i, (id, rect)) in placed.iter().enumerate() {
        let Some(node) = tree.get(*id) else { continue };
        let copies = placed[..i]
            .iter()
            .filter(|(other, at)| {
                at == rect && tree.get(*other).is_some_and(|o| o.kind == node.kind)
            })
            .count();
        if copies == 1 {
            let widget = tree
                .document_path(*id)
                .map(|path| (crate::describe_node(node), path));
            out.push((
                widget,
                "An identical widget lies exactly under this one. Delete one of them, or move it out from under.".to_string(),
                false,
            ));
        }
    }
    // Once a name, at its second holder: four scales sharing one is one
    // thing to know, not three.
    for (i, (name, id)) in names.iter().enumerate() {
        let before = names[..i].iter().filter(|(n, _)| n == name).count();
        let sharing = names.iter().filter(|(n, _)| n == name).count();
        if before == 1
            && let Some(node) = tree.get(*id)
        {
            let widget = tree
                .document_path(*id)
                .map(|path| (crate::describe_node(node), path));
            out.push((
                widget,
                format!("{sharing} widgets share the name \"{name}\". Anything that asks for it by name gets the first; rename them to tell them apart."),
                false,
            ));
        }
    }
    out
}

/// Whether a widget of this kind exists to follow a reading.
fn moves(kind: &Kind) -> bool {
    crate::zones_ui::zones_of(kind).is_some() || matches!(kind, Kind::Needle { .. })
}

/// The lamp a pin's label seems to describe, when that is not the lamp the
/// pin is set to: "high beam lamp" on a pin carrying `LOW_BEAM`.
fn label_disagrees(label: &str, own: &str) -> Option<&'static str> {
    let upper = label.to_ascii_uppercase();
    let words: Vec<&str> = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let named = |name: &str| name.split('_').all(|part| words.contains(&part));
    if named(own) {
        return None;
    }
    copilot::cogware_can::indicators::ALL_INDICATORS
        .iter()
        .map(|i| i.name())
        // A one-word lamp such as OIL would match half the labels on a loom.
        .filter(|name| name.contains('_'))
        .find(|name| named(name))
}

/// Everything wrong with one display's wiring.
pub(crate) fn pin_findings(pins: &Pins) -> Vec<String> {
    let mut out = Vec::new();
    for pin in pins.mapped() {
        if let (Some(label), Some(lamp)) = (pin.label.as_deref(), pin.indicator())
            && let Some(other) = label_disagrees(label, lamp.name())
        {
            out.push(format!(
                "Pin {} is labelled \"{label}\" but is set to {}, not {other}.",
                pin.pin,
                lamp.name()
            ));
        }
    }
    out
}

/// A display whose scenes are not all one size, named with the two that
/// differ.
fn size_finding(rig: &Rig, d: usize, sizes: &[Option<(u32, u32)>]) -> Option<String> {
    let mut known = sizes
        .iter()
        .enumerate()
        .filter_map(|(m, s)| s.map(|s| (m, s)));
    let (first, size) = known.next()?;
    let (other, differs) = known.find(|(_, s)| *s != size)?;
    Some(format!(
        "{}: {} is {} × {} but {} is {} × {}.",
        rig.displays[d].name,
        rig.modes[first],
        size.0,
        size.1,
        rig.modes[other],
        differs.0,
        differs.1
    ))
}

impl App {
    /// Check every scene and the rig, or the one scene open with no rig.
    pub(crate) fn check_all(&self) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut add = |at, place: &str, said: Vec<Said>| {
            out.extend(said.into_iter().map(|(widget, text, fault)| Finding {
                at,
                place: place.to_string(),
                widget,
                text,
                fault,
            }));
        };
        let Some(session) = self.rig.as_ref() else {
            add((0, 0), "Scene", scene_findings(&self.preview));
            add((0, 0), "Scene", self.unused_atlases());
            return out;
        };
        let rig = &session.rig;
        let mut wiring: Vec<Said> = Vec::new();
        for (d, display) in rig.displays.iter().enumerate() {
            let mut sizes = Vec::new();
            for (m, mode) in rig.modes.iter().enumerate() {
                let loaded;
                let preview = if m != session.mode {
                    let Some(path) = session.scene_path_in(d, m) else {
                        continue;
                    };
                    loaded = crate::rig::Doc::open(path, display.node).preview;
                    &loaded
                } else if d == session.active {
                    &self.preview
                } else {
                    &session.docs[d].preview
                };
                sizes.push(
                    (preview.error.is_none() && preview.tree.is_some())
                        .then(|| preview.scene_size()),
                );
                let place = format!("{} · {mode}", display.name);
                add((d, m), &place, scene_findings(preview));
            }
            wiring.extend(
                pin_findings(&display.pins)
                    .into_iter()
                    .map(|text| (None, format!("{}: {text}", display.name), false)),
            );
            wiring.extend(size_finding(rig, d, &sizes).map(|text| (None, text, true)));
        }
        wiring.extend(self.unused_atlases());
        add((session.active, session.mode), "Rig", wiring);
        out
    }

    /// A note for each atlas in the `fonts` folder that no scene beside it
    /// lists. Nothing removes them, so this is where they come to light.
    fn unused_atlases(&self) -> Vec<Said> {
        let Some(path) = self.path.as_deref() else {
            return Vec::new();
        };
        let folder = path.parent().unwrap_or(std::path::Path::new("."));
        crate::outliner::typeface::unused_atlases(folder, Some((path, &self.text)))
            .into_iter()
            .map(|name| {
                let text = format!("No scene in this folder uses fonts/{name}.cpfn");
                (None, text, false)
            })
            .collect()
    }

    /// Bring a finding's widget up: its mode, its display, then the widget.
    fn show_finding(&mut self, finding: &Finding) {
        let (display, mode) = finding.at;
        if self.rig.as_ref().is_some_and(|s| s.mode != mode) {
            self.set_mode(mode);
        }
        // A switch with unsaved work asks first, and has not happened yet.
        if self.rig.as_ref().is_some_and(|s| s.mode != mode) {
            return;
        }
        if self.rig.as_ref().is_some_and(|s| s.active != display) {
            self.activate(display);
        }
        let id = finding
            .widget
            .as_ref()
            .and_then(|(_, path)| crate::ops::node_at(self.preview.tree.as_ref()?, path));
        if id.is_some() {
            self.select(id);
            self.reveal = true;
            self.pane = crate::Pane::Props;
        }
    }

    /// The Check window: the list, grouped by where each finding is.
    pub(crate) fn check_window(&mut self, ctx: &egui::Context) {
        let Some(findings) = self.check.take() else {
            return;
        };
        let mut open = true;
        let mut again = false;
        let mut show = None;
        egui::Window::new("Check")
            .id(egui::Id::new("check"))
            .collapsible(false)
            .default_width(520.0)
            .default_height(420.0)
            .vscroll(true)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    again = ui.button("Check again").clicked();
                    ui.label(summary(&findings));
                });
                ui.weak("Other modes are checked as saved; save first to include open edits.");
                let mut place = "";
                for (index, finding) in findings.iter().enumerate() {
                    if finding.place != place {
                        place = &finding.place;
                        ui.add_space(6.0);
                        ui.strong(place);
                    }
                    ui.horizontal_wrapped(|ui| {
                        let colour = if finding.fault {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, colour);
                        if let Some((name, _)) = &finding.widget
                            && ui.link(name).on_hover_text("Select it.").clicked()
                        {
                            show = Some(index);
                        }
                        ui.label(&finding.text);
                    });
                }
            });
        if let Some(index) = show {
            self.show_finding(&findings[index]);
        }
        if again {
            self.check = Some(self.check_all());
        } else if open {
            self.check = Some(findings);
        }
    }
}

/// The count line at the top of the window.
pub(crate) fn summary(findings: &[Finding]) -> String {
    let faults = findings.iter().filter(|f| f.fault).count();
    let notes = findings.len() - faults;
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    match (faults, notes) {
        (0, 0) => "No problems.".to_string(),
        (f, 0) => plural(f, "problem"),
        (0, n) => plural(n, "note"),
        (f, n) => format!("{}, {}", plural(f, "problem"), plural(n, "note")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"children":[
{"type":"metal","rect":[2,150,400,60],"name":"strip","children":[
  {"type":"label","rect":[390,0,40,20],"text":"x"}]},
{"type":"bar","rect":[5,5,30,10],"name":"loose"},
{"type":"bar","rect":[5,25,30,10],"name":"rpm","bind":{"gauge":"RPM","min":0,"max":8000}},
{"type":"bar","rect":[5,45,30,10],"name":"rpm","bind":{"gauge":"RPM","min":0,"max":8000}}]}}"##;

    #[test]
    fn a_scene_reports_what_hangs_off_what_never_moves_and_shared_names() {
        let a = crate::tests::app(SCENE, "loose");
        let said = scene_findings(&a.preview);
        let texts: Vec<&str> = said.iter().map(|s| s.1.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Past the display edge: right 2 px, bottom 10 px",
                "No data source, so it never moves.",
                "2 widgets share the name \"rpm\". Anything that asks for it by name gets the first; rename them to tell them apart.",
            ]
        );
        // The label inside the strip hangs over too, and is not listed again.
        assert_eq!(said[0].0.as_ref().unwrap().1, [0]);
        assert!(said[0].2 && !said[1].2);
    }

    #[test]
    fn a_copy_left_lying_on_its_original_is_reported_once() {
        let scene = r##"{"width":100,"height":50,"root":{"type":"panel","rect":[0,0,100,50],"name":"root","children":[
{"type":"label","rect":[5,5,30,10],"text":"MPG"},
{"type":"label","rect":[5,5,30,10],"text":"MPG"},
{"type":"label","rect":[5,5,30,10],"text":"MPG"},
{"type":"label","rect":[5,5,30,10],"text":"other"}]}}"##;
        let a = crate::tests::app(scene, "root");
        let said = scene_findings(&a.preview);
        let stacked: Vec<_> = said
            .iter()
            .filter(|s| s.1.starts_with("An identical"))
            .collect();
        assert_eq!(stacked.len(), 1);
        assert_eq!(stacked[0].0.as_ref().unwrap().1, [1]);
    }

    #[test]
    fn a_label_naming_another_lamp_is_caught_and_a_matching_one_is_not() {
        assert_eq!(
            label_disagrees("high beam lamp", "LOW_BEAM"),
            Some("HIGH_BEAM")
        );
        assert_eq!(label_disagrees("left turn lamp", "TURN_LEFT"), None);
        assert_eq!(label_disagrees("headlights on", "LOW_BEAM"), None);
    }

    #[test]
    fn a_mislabelled_pin_is_reported_with_both_lamps() {
        let rig = copilot::rig::parse(
            r#"{"modes":["a"],"displays":[{"name":"c","node":"0x01","gpio":4,
            "pins":[{"pin":1,"dir":"out","indicator":"TURN_LEFT","label":"right turn lamp"},
                    {"pin":2,"indicator":"LOW_BEAM"}],
            "scenes":{"a":"a.scene"}}]}"#,
        )
        .unwrap();
        assert_eq!(
            pin_findings(&rig.displays[0].pins),
            ["Pin 1 is labelled \"right turn lamp\" but is set to TURN_LEFT, not TURN_RIGHT."]
        );
    }

    #[test]
    fn showing_a_finding_selects_its_widget() {
        let mut a = crate::tests::app(SCENE, "loose");
        let found = a.check_all();
        assert_eq!(summary(&found), "1 problem, 2 notes");
        a.show_finding(&found[0]);
        let tree = a.preview.tree.as_ref().unwrap();
        assert_eq!(a.selected, tree.find("strip"));
    }
}
