// SPDX-License-Identifier: GPL-3.0-only
//! Copying widgets: to the clipboard and back, and from one drive mode's
//! scene into the others.
//!
//! What is copied is the widget's own source text, so it pastes into any
//! scene, in this window or another, where it was and as it was.

use copilot::scene::Step;
use copilot::widget::{NodeId, Tree};

use crate::App;
use crate::ops::{doc_path, node_at};

/// The widgets in clipboard text, each as its own source. Empty when the
/// text is not a run of widgets.
pub(crate) fn widgets_in(text: &str) -> Vec<String> {
    let wrapped = format!("[{text}\n]");
    let mut out = Vec::new();
    while let Some(span) = copilot::scene::locate(&wrapped, &[Step::Index(out.len())]) {
        match wrapped.get(span.start..span.end) {
            Some(one) if one.starts_with('{') => out.push(one.to_string()),
            _ => return Vec::new(),
        }
    }
    out
}

/// `widget` added to the children of the object at `path` in `text`, at
/// `at`, making the list when the object has none.
pub(crate) fn put_into(text: &str, path: &[Step<'_>], at: usize, widget: &str) -> Option<String> {
    let mut kids = path.to_vec();
    kids.push(Step::Key("children"));
    if copilot::scene::locate(text, &kids).is_some() {
        copilot::scene::insert(text, &kids, at, widget)
    } else {
        copilot::scene::set(text, path, "children", &crate::alloc_array(widget))
    }
}

/// Where a widget sits, in terms another scene can be asked about.
pub(crate) struct Origin {
    /// Its own name, if it has one.
    pub name: Option<String>,
    /// Its parent's name, or `None` when the parent is the scene itself.
    /// `Some(None)` is a parent with no name, which no other scene can find.
    pub parent: Option<Option<String>>,
}

/// The tree a scene's text builds.
fn tree_of(text: &str) -> Option<Tree> {
    let doc = copilot::scene::parse(text).ok()?;
    Some(copilot::scene::build_scene(&doc).ok()?.tree)
}

/// `scene` with `widget` in it: over the widget of the same name when there
/// is one, or else added to the same parent it has here.
pub(crate) fn carried(scene: &str, widget: &str, origin: &Origin) -> Result<String, &'static str> {
    let tree = tree_of(scene).ok_or("its scene does not load")?;
    let path_of = |name: &str| tree.find(name).and_then(|id| tree.document_path(id));
    if let Some(path) = origin.name.as_deref().and_then(path_of) {
        let span =
            copilot::scene::locate(scene, &doc_path(&path)).ok_or("it could not be found")?;
        let mut out = scene.to_string();
        out.replace_range(span.start..span.end, widget);
        return Ok(out);
    }
    let into = match &origin.parent {
        None => Vec::new(),
        Some(Some(parent)) => path_of(parent).ok_or("its panel is not in that mode")?,
        Some(None) => return Err("its panel has no name to find it by"),
    };
    put_into(scene, &doc_path(&into), usize::MAX, widget).ok_or("it could not be added")
}

impl App {
    /// The source text of each selected widget, outermost only.
    fn selected_texts(&self) -> Vec<(Vec<usize>, String)> {
        self.top_paths()
            .into_iter()
            .filter_map(|p| {
                let span = copilot::scene::locate(&self.text, &doc_path(&p))?;
                Some((p, self.text.get(span.start..span.end)?.to_string()))
            })
            .collect()
    }

    /// Copy the selection.
    pub(crate) fn copy_selected(&mut self) -> bool {
        let texts: Vec<String> = self.selected_texts().into_iter().map(|t| t.1).collect();
        if texts.is_empty() {
            self.status = "Select a widget to copy.".into();
            return false;
        }
        self.status = format!("Copied {}", texts.len());
        self.clipboard = (texts.join(",\n"), true);
        true
    }

    /// Copy the selection and delete it.
    pub(crate) fn cut_selected(&mut self) {
        if self.copy_selected() {
            self.delete_selected();
        }
    }

    /// Paste what this editor last copied.
    pub(crate) fn paste(&mut self) {
        let text = self.clipboard.0.clone();
        self.paste_text(&text);
    }

    /// Paste widgets from clipboard text, each where it was in the scene it
    /// came from, and select them.
    pub(crate) fn paste_text(&mut self, text: &str) {
        let widgets = widgets_in(text);
        if widgets.is_empty() {
            self.status = "The clipboard does not hold widgets.".into();
            return;
        }
        let Some((into, at)) = self.landing() else {
            self.status = "The scene has an error; fix it before pasting.".into();
            return;
        };
        let before = self.text.clone();
        self.checkpoint();
        for (i, widget) in widgets.iter().enumerate() {
            match self.put_inside(into, at + i, widget) {
                Some(t) => self.text = t,
                // Part of a paste is not a paste: the count and the
                // selection afterwards would both be wrong.
                None => {
                    self.text.clone_from(&before);
                    break;
                }
            }
        }
        self.reload();
        if self.text == before || self.preview.error.is_some() {
            // A widget that names something this scene lacks would leave it
            // unable to load; better to refuse than to paste an error.
            self.text = before;
            self.undo.pop();
            self.reload();
            self.status = "Those widgets cannot be pasted into this scene.".into();
            return;
        }
        self.dirty = true;
        let pasted: Vec<NodeId> = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.get(into))
            .map(|n| {
                n.children
                    .iter()
                    .skip(at)
                    .take(widgets.len())
                    .copied()
                    .collect()
            })
            .unwrap_or_default();
        self.select_many(pasted);
        self.status = format!("Pasted {}", widgets.len());
    }

    /// Where widget `path` sits, for finding the same place in another scene.
    fn origin(&self, path: &[usize]) -> Option<Origin> {
        let tree = self.preview.tree.as_ref()?;
        let node = tree.get(node_at(tree, path)?)?;
        let parent = match path.len() {
            0 => return None,
            1 => None,
            n => Some(tree.get(node_at(tree, &path[..n - 1])?)?.name.clone()),
        };
        Some(Origin {
            name: node.name.clone(),
            parent,
        })
    }

    /// Put the selection into this display's scene in every other mode: over
    /// the widget of the same name there, or added where it sits here.
    ///
    /// Written straight to those files, as a mode edit is; they are not open
    /// and have no undo to take part in.
    pub(crate) fn send_to_modes(&mut self) {
        let Some(session) = self.rig.as_ref() else {
            self.status = "Open a rig to copy between its modes.".into();
            return;
        };
        let widgets: Vec<(Origin, String)> = self
            .selected_texts()
            .into_iter()
            .filter_map(|(path, text)| Some((self.origin(&path)?, text)))
            .collect();
        if widgets.is_empty() {
            self.status = "Select a widget to copy to the other modes.".into();
            return;
        }
        let (mut done, mut skipped) = (Vec::new(), Vec::new());
        for (m, mode) in session.rig.modes.iter().enumerate() {
            if m == session.mode {
                continue;
            }
            let here = session.scene_path_in(session.active, session.mode);
            let outcome = session
                .scene_path_in(session.active, m)
                .ok_or("it has no scene")
                // The open scene is this window's to save, not a file to
                // rewrite underneath it.
                .and_then(|path| match here == Some(path.clone()) {
                    true => Err("it shares this mode's scene"),
                    false => Ok(path),
                })
                .and_then(|path| {
                    let mut scene =
                        std::fs::read_to_string(&path).map_err(|_| "its scene cannot be read")?;
                    for (origin, widget) in &widgets {
                        scene = carried(&scene, widget, origin)?;
                    }
                    // One that no longer loads would be a mode with no face.
                    tree_of(&scene).ok_or("the result would not load")?;
                    std::fs::write(&path, scene).map_err(|_| "its scene cannot be written")
                });
            match outcome {
                Ok(()) => done.push(mode.as_str()),
                Err(why) => skipped.push(format!("{mode} ({why})")),
            }
        }
        self.status = match (done.is_empty(), skipped.is_empty()) {
            (_, true) => format!("Copied to {}.", done.join(", ")),
            (true, false) => format!("Not copied: {}.", skipped.join(", ")),
            (false, false) => format!(
                "Copied to {}. Not copied: {}.",
                done.join(", "),
                skipped.join(", ")
            ),
        };
    }

    /// Clipboard keys, while no text field has the caret, and the system
    /// clipboard's copy of what was last copied here.
    pub(crate) fn clipboard_keys(&mut self, ctx: &egui::Context) {
        if !ctx.wants_keyboard_input() && self.preview.error.is_none() {
            for event in ctx.input(|i| i.events.clone()) {
                match event {
                    egui::Event::Copy => {
                        self.copy_selected();
                    }
                    egui::Event::Cut => self.cut_selected(),
                    egui::Event::Paste(text) => self.paste_text(&text),
                    _ => {}
                }
            }
        }
        if std::mem::take(&mut self.clipboard.1) {
            ctx.copy_text(self.clipboard.0.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"children":[
{"type":"panel","rect":[100,50,200,100],"name":"box","children":[
  {"type":"bar","rect":[10,10,40,20],"name":"inner"}]},
{"type":"bar","rect":[5,5,30,10],"name":"a"},
{"type":"label","rect":[300,150,50,20],"text":"km/h"}]}}"##;

    const OTHER: &str = r##"{"width":400,"height":200,"root":{"type":"panel","rect":[0,0,400,200],"children":[
{"type":"bar","rect":[1,1,9,9],"name":"a","fill":"#ff0000"},
{"type":"panel","rect":[100,50,200,100],"name":"box"}]}}"##;

    fn names(a: &App) -> Vec<String> {
        crate::tests::shape(a).into_iter().map(|s| s.1).collect()
    }

    #[test]
    fn a_copy_pastes_into_another_scene_where_it_was() {
        let mut a = crate::tests::app(SCENE, "box");
        assert!(a.copy_selected());
        let copied = a.clipboard.0.clone();
        let mut b = crate::tests::app(OTHER, "a");
        b.select(None);
        b.paste_text(&copied);
        let tree = b.preview.tree.as_ref().unwrap();
        let inner = tree.find("inner").unwrap();
        assert_eq!(tree.absolute_rect(inner).unwrap().left(), 110);
        assert_eq!(
            b.selected
                .and_then(|id| tree.get(id)?.name.clone())
                .as_deref(),
            Some("box")
        );
        b.undo();
        assert_eq!(b.text, OTHER);
    }

    #[test]
    fn text_that_is_not_widgets_changes_nothing() {
        let mut a = crate::tests::app(SCENE, "a");
        for junk in ["hello", "[1, 2]", "", "{\"type\":\"nonsense\"}"] {
            a.paste_text(junk);
            assert_eq!(a.text, SCENE, "{junk}");
        }
        assert!(a.undo.is_empty());
    }

    #[test]
    fn cutting_two_and_pasting_brings_both_back() {
        let mut a = crate::tests::app(SCENE, "a");
        let b = a.preview.tree.as_ref().unwrap().find("box").unwrap();
        a.extra.push(b);
        let before = names(&a);
        a.cut_selected();
        assert_eq!(names(&a).len(), before.len() - 3);
        a.paste();
        assert_eq!(names(&a).len(), before.len());
        assert_eq!(a.members().len(), 2);
    }

    #[test]
    fn a_widget_carried_to_another_mode_replaces_its_namesake_or_joins_its_panel() {
        let named = Origin {
            name: Some("a".into()),
            parent: None,
        };
        let out = carried(
            OTHER,
            r#"{"type":"bar","rect":[5,5,30,10],"name":"a"}"#,
            &named,
        )
        .unwrap();
        let tree = tree_of(&out).unwrap();
        assert_eq!(tree.get(tree.find("a").unwrap()).unwrap().rect.left(), 5);
        assert_eq!(tree.len(), tree_of(OTHER).unwrap().len());

        let nested = Origin {
            name: Some("inner".into()),
            parent: Some(Some("box".into())),
        };
        let out = carried(
            OTHER,
            r#"{"type":"bar","rect":[10,10,40,20],"name":"inner"}"#,
            &nested,
        )
        .unwrap();
        let tree = tree_of(&out).unwrap();
        let inner = tree.find("inner").unwrap();
        assert_eq!(tree.get(inner).unwrap().parent, tree.find("box"));

        let lost = Origin {
            name: None,
            parent: Some(Some("gone".into())),
        };
        assert_eq!(
            carried(OTHER, "{}", &lost),
            Err("its panel is not in that mode")
        );
        let anonymous = Origin {
            name: None,
            parent: Some(None),
        };
        assert!(carried(OTHER, "{}", &anonymous).is_err());
    }
}
