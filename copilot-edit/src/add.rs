// SPDX-License-Identifier: GPL-3.0-only
//! Adding a widget: where it goes in the tree and where it lands on screen.

use copilot::widget::{Kind, NodeId};

use crate::App;
use crate::ops::node_at;
use crate::starter::starter_widget;

/// The shorter side of the scene the starter sizes were drawn for. A larger
/// scene gets its new widgets larger in proportion, so one is not a speck.
const STARTER_SCENE: u32 = 240;

impl App {
    /// Where a new widget goes: inside the selection when that is something
    /// that holds others, or else straight after it in its parent.
    pub(crate) fn landing(&self) -> Option<(NodeId, usize)> {
        let tree = self.preview.tree.as_ref()?;
        let root = self.doc_root()?;
        let end = |id: NodeId| tree.get(id).map(|n| (id, n.children.len()));
        let Some(selected) = self.selected else {
            return end(root);
        };
        let holds = matches!(
            tree.get(selected)?.kind,
            Kind::Panel { .. } | Kind::RoundRect { .. } | Kind::Pager { .. }
        );
        if holds || selected == root {
            return end(selected);
        }
        let path = tree.document_path(selected)?;
        let (index, above) = path.split_last()?;
        Some((node_at(tree, above)?, index + 1))
    }

    /// Add a new widget of `kind` in the middle of what the canvas is
    /// showing, and select it.
    pub(crate) fn add_child(&mut self, kind: &str) {
        let beside = kind.starts_with("shine:").then(|| self.shiny_place(kind));
        let beside = beside.flatten();
        let Some((into, at)) = beside.map(|b| b.0).or_else(|| self.landing()) else {
            self.status = "The scene has an error; fix it before adding widgets.".into();
            return;
        };
        let mut text = self.placed(into, &starter_widget(kind));
        if let Some((_, rect)) = beside {
            let rect = crate::node::rect_text(rect);
            text = copilot::scene::edit::set(&text, &[], "rect", &rect).unwrap_or(text);
        }
        let text = text.replace(crate::starter::ready::BAR_NAME, &self.free_name("bar"));
        self.checkpoint();
        match self.put_inside(into, at, &text) {
            Some(t) => {
                self.text = t;
                self.dirty = true;
                self.reload();
                // Selected so the properties pane shows it and the next key
                // or drag acts on it.
                let added = self
                    .preview
                    .tree
                    .as_ref()
                    .and_then(|t| t.get(into)?.children.get(at).copied());
                self.select(added);
                self.status.clear();
                if kind.starts_with("shine:") && beside.is_none() {
                    self.status =
                        "Put its box beside or over what it should reflect; it shows nothing on its own."
                            .into();
                }
            }
            None => self.status = "Cannot add a widget there.".into(),
        }
    }

    /// Where a reflection of the selected widget goes: straight after it in
    /// its parent, on the shelf under it or as glass over it. `None` with
    /// nothing selected, or no screen left there.
    fn shiny_place(&self, kind: &str) -> Option<((NodeId, usize), copilot::Rect)> {
        let tree = self.preview.tree.as_ref()?;
        let id = self.selected.filter(|&id| Some(id) != self.doc_root())?;
        let of = tree.absolute_rect(id)?;
        let parent = tree.get(id)?.parent?;
        let box_on_screen = if kind == "shine:shelf" {
            let deep = (of.size.h / 2).max(8);
            copilot::Rect::new(of.left(), of.bottom(), of.size.w, deep)
        } else {
            // Room round it for the second image.
            of.inset(-((of.size.h / 8).max(8) as i32))
        };
        let (w, h) = self.preview.scene_size();
        let shown = box_on_screen.intersection(copilot::Rect::new(0, 0, w, h))?;
        let origin = tree.absolute_rect(parent)?;
        let rect = shown.translate(-origin.left(), -origin.top());
        Some(((parent, tree.index_in_parent(id)? + 1), rect))
    }

    /// `base`, or `base` and the first number that makes a name no widget
    /// in the scene has yet.
    fn free_name(&self, base: &str) -> String {
        let taken = |name: &str| {
            self.preview
                .tree
                .as_ref()
                .is_some_and(|t| t.find(name).is_some())
        };
        core::iter::once(base.to_string())
            .chain((2..).map(|n| format!("{base} {n}")))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_string())
    }

    /// `widget` with its box scaled for this scene and centred on the middle
    /// of the view, in the coordinates of `into`.
    fn placed(&self, into: NodeId, widget: &str) -> String {
        let scene = self.preview.scene_size();
        let factor = (scene.0.min(scene.1) / STARTER_SCENE).max(1);
        let grown = grown(widget, factor);
        let widget = grown.as_deref().unwrap_or(widget);
        let Some([_, _, w, h]) = rect_of(widget) else {
            return widget.to_string();
        };
        let middle = self.look_at.unwrap_or(copilot::Point {
            x: scene.0 as i32 / 2,
            y: scene.1 as i32 / 2,
        });
        // Inside the scene whatever the view is showing: a widget added
        // while panned off into the letterbox would never be seen.
        let cx = middle.x.clamp(w / 2, (scene.0 as i32 - w / 2).max(w / 2));
        let cy = middle.y.clamp(h / 2, (scene.1 as i32 - h / 2).max(h / 2));
        let origin = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| t.absolute_rect(into))
            .map_or((0, 0), |r| (r.left(), r.top()));
        let rect = format!(
            "[{}, {}, {w}, {h}]",
            cx - w / 2 - origin.0,
            cy - h / 2 - origin.1
        );
        copilot::scene::edit::set(widget, &[], "rect", &rect).unwrap_or_else(|| widget.to_string())
    }
}

/// One widget's text made `factor` times the size, with whatever it holds
/// and its line weights, so a gauge of several parts grows as one thing.
fn grown(widget: &str, factor: u32) -> Option<String> {
    let [_, _, w, h] = rect_of(widget)?;
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let doc = format!(r#"{{"width":{w},"height":{h},"root":{widget}}}"#);
    let tree = copilot::scene::build(&copilot::scene::parse(&doc).ok()?).ok()?;
    let root = tree.get(copilot::widget::ROOT)?.children.first().copied()?;
    let from = tree.absolute_rect(root)?;
    let to = copilot::Rect::new(from.left(), from.top(), w * factor, h * factor);
    let out = crate::rescale::scale_widgets(&doc, &tree, &[root], from, to)?;
    let span = copilot::scene::locate(&out, &[copilot::scene::Step::Key("root")])?;
    out.get(span.start..span.end).map(str::to_owned)
}

/// The `rect` of one widget's text.
fn rect_of(widget: &str) -> Option<[i32; 4]> {
    let value = copilot::scene::parse(widget).ok()?;
    let rect = value.get("rect")?.as_array()?;
    let mut out = [0; 4];
    for (slot, v) in out.iter_mut().zip(rect) {
        *slot = v.as_f64()? as i32;
    }
    (rect.len() == 4).then_some(out)
}

#[cfg(test)]
mod tests {
    const SCENE: &str = r##"{"width":2400,"height":960,"root":{"type":"panel","rect":[0,0,2400,960],"name":"root","children":[
{"type":"label","rect":[10,10,50,20],"name":"first","text":"a"},
{"type":"panel","rect":[1000,400,400,200],"name":"box"},
{"type":"label","rect":[10,40,50,20],"name":"last","text":"b"}]}}"##;

    fn names(a: &crate::App) -> Vec<String> {
        let tree = a.preview.tree.as_ref().unwrap();
        let root = tree.get(a.doc_root().unwrap()).unwrap();
        root.children
            .iter()
            .map(|c| crate::starter::kind_name(&tree.get(*c).unwrap().kind).to_string())
            .collect()
    }

    #[test]
    fn a_widget_added_with_a_leaf_selected_goes_after_it_not_inside_it() {
        let mut a = crate::tests::app(SCENE, "first");
        a.add_child("bar");
        a.add_child("led");
        assert_eq!(names(&a), ["label", "bar", "led", "panel", "label"]);
    }

    #[test]
    fn a_widget_added_with_a_panel_selected_goes_inside_it() {
        let mut a = crate::tests::app(SCENE, "box");
        a.add_child("bar");
        let tree = a.preview.tree.as_ref().unwrap();
        let bar = tree.get(a.selected.unwrap()).unwrap();
        assert!(matches!(bar.kind, copilot::widget::Kind::Bar { .. }));
        assert_eq!(names(&a).len(), 3);
        // Centred on the scene's middle, which is inside the box, and four
        // times the size it would be on a bench panel.
        let on_screen = tree.absolute_rect(a.selected.unwrap()).unwrap();
        assert_eq!((on_screen.size.w, on_screen.size.h), (256, 96));
        assert_eq!((on_screen.left(), on_screen.top()), (1072, 432));
    }

    #[test]
    fn a_widget_lands_where_the_view_is_looking_but_never_off_the_scene() {
        let mut a = crate::tests::app(SCENE, "root");
        a.look_at = Some(copilot::Point { x: 600, y: 300 });
        a.add_child("bar");
        let tree = a.preview.tree.as_ref().unwrap();
        let r = tree.absolute_rect(a.selected.unwrap()).unwrap();
        assert_eq!((r.left() + 128, r.top() + 48), (600, 300));

        a.look_at = Some(copilot::Point { x: -5000, y: 9000 });
        a.selected = a.doc_root();
        a.add_child("bar");
        let tree = a.preview.tree.as_ref().unwrap();
        let r = tree.absolute_rect(a.selected.unwrap()).unwrap();
        assert_eq!((r.left(), r.bottom()), (0, 960));
    }

    #[test]
    fn a_reflection_goes_beside_what_is_selected_and_otherwise_in_the_middle() {
        let rect = |a: &crate::App| {
            assert!(a.preview.error.is_none(), "{:?}", a.preview.error);
            let tree = a.preview.tree.as_ref().unwrap();
            tree.absolute_rect(a.selected.unwrap()).unwrap()
        };
        let mut a = crate::tests::app(SCENE, "box");
        a.add_child("shine:shelf");
        assert_eq!(names(&a), ["label", "panel", "reflection", "label"]);
        assert_eq!(rect(&a), copilot::Rect::new(1000, 600, 400, 100));
        let mut a = crate::tests::app(SCENE, "box");
        a.add_child("shine:glass");
        assert_eq!(rect(&a), copilot::Rect::new(975, 375, 450, 250));
        let mut a = crate::tests::app(SCENE, "root");
        a.add_child("shine:shelf");
        assert_eq!(rect(&a).size.w, 640);
        assert!(a.status.contains("beside"));
    }
}
