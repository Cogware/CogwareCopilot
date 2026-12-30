// SPDX-License-Identifier: GPL-3.0-only
//! The commands that change the document.
//!
//! Every one of them edits the *text* and lets the tree be rebuilt from it,
//! rather than editing the tree and serialising. That is what keeps comments,
//! key order and blank lines intact through an edit, and it is why these live
//! together: they all share the same discipline about locating a span and
//! splicing bytes into it.

use copilot::scene::Step;
use copilot::widget::NodeId;

use crate::canvas::Gesture;
use crate::outliner::typeface::{Before, rescaled};
use crate::{App, rect_text, rescale};

impl App {
    /// Rescale the whole document to `w` by `h`, as one undo step.
    pub(crate) fn apply_rescale(&mut self, w: u32, h: u32) {
        let from = self.preview.scene_size();
        if from == (w, h) {
            self.status = "Already that size".into();
            return;
        }
        let Some(tree) = self.preview.tree.as_ref() else {
            self.status = "Nothing to rescale: the scene does not build".into();
            return;
        };
        let Some(out) = rescale::rescale(&self.text, tree, from, (w, h)) else {
            self.status = "Could not rescale: a rect is not four numbers".into();
            return;
        };
        let before = Before {
            text: &self.text,
            tree,
            files: &self.preview.font_files,
        };
        let by = ((w, from.0), (h, from.1));
        let recut = self
            .fonts_dir()
            .and_then(|dir| rescaled(&before, &out, None, by, &dir));
        let (out, kept) = recut.unwrap_or((out, 0));
        self.checkpoint();
        self.text = out;
        self.dirty = true;
        self.reload();
        self.status = format!("Rescaled {}x{} to {w}x{h}", from.0, from.1);
        if kept > 0 {
            self.status += &format!(". {kept} labels are too large to cut and kept their atlas");
        }
    }

    /// Set one field of widget `id` in the *text*, adding it if the author
    /// never wrote it. `g` is the gesture the edit belongs to, for undo.
    pub(crate) fn set_field_of(
        &mut self,
        id: NodeId,
        g: Option<Gesture>,
        field: &str,
        value: &str,
    ) {
        let Some(path) = self.node_path(id) else {
            return;
        };
        self.begin_edit(g);
        let Some(out) = copilot::scene::edit::set(&self.text, &path, field, value) else {
            self.status = format!("Could not write `{field}` to that widget");
            return;
        };
        self.text = out;
        self.dirty = true;
        self.reload();
    }

    /// Set several fields of widget `id` as one edit and one undo step. A
    /// value of `None` takes that field off.
    pub(crate) fn set_fields_of(
        &mut self,
        id: NodeId,
        g: Option<Gesture>,
        fields: &[(&str, Option<String>)],
    ) {
        let Some(path) = self.node_path(id) else {
            return;
        };
        let mut text = self.text.clone();
        for (field, value) in fields {
            let next = match value {
                Some(value) => copilot::scene::edit::set(&text, &path, field, value),
                // A field that is not there has already been taken off.
                None => copilot::scene::unset(&text, &path, field).or(Some(text.clone())),
            };
            let Some(next) = next else {
                self.status = format!("Could not write `{field}` to that widget");
                return;
            };
            text = next;
        }
        self.begin_edit(g);
        self.text = text;
        self.dirty = true;
        self.reload();
    }

    /// Take `field` off widget `id`, so it goes back to whatever the default
    /// or its parent says.
    pub(crate) fn unset_field_of(&mut self, id: NodeId, field: &str) {
        let Some(path) = self.node_path(id) else {
            return;
        };
        let Some(out) = copilot::scene::unset(&self.text, &path, field) else {
            self.status = format!("`{field}` is not set on that widget");
            return;
        };
        self.checkpoint();
        self.text = out;
        self.dirty = true;
        self.reload();
    }

    /// Set a key on the scene itself rather than on a widget: `width`,
    /// `antialias`, the things the whole picture takes.
    pub(crate) fn set_scene_field(&mut self, field: &str, value: &str) {
        let Some(out) = copilot::scene::set(&self.text, &[], field, value) else {
            self.status = format!("Could not write `{field}` to the scene");
            return;
        };
        self.checkpoint();
        self.text = out;
        self.dirty = true;
        self.reload();
    }

    /// Take a key off the scene itself, so it goes back to its default.
    pub(crate) fn unset_scene_field(&mut self, field: &str) {
        let Some(out) = copilot::scene::unset(&self.text, &[], field) else {
            self.status = format!("`{field}` is not set on the scene");
            return;
        };
        self.checkpoint();
        self.text = out;
        self.dirty = true;
        self.reload();
    }

    /// The document path of the selected widget's *parent* array, and the
    /// selected widget's index within it.
    pub(crate) fn selected_slot(&self) -> Option<(Vec<Step<'static>>, usize)> {
        let tree = self.preview.tree.as_ref()?;
        let indices = tree.document_path(self.selected?)?;
        let (last, parents) = indices.split_last()?;
        let mut path = doc_path(parents);
        path.push(Step::Key("children"));
        Some((path, *last))
    }

    /// The document path of `id` itself.
    pub(crate) fn node_path(&self, id: NodeId) -> Option<Vec<Step<'static>>> {
        Some(doc_path(&self.preview.tree.as_ref()?.document_path(id)?))
    }

    /// The text with `text` put inside `parent`'s child list at `at`.
    ///
    /// Creates the list when the widget has never had one: a scene file omits
    /// `children` from every leaf, which is most of the file.
    pub(crate) fn put_inside(&mut self, parent: NodeId, at: usize, text: &str) -> Option<String> {
        let path = self.node_path(parent)?;
        self.put_at(&path, at, text)
    }

    /// [`Self::put_inside`], for a parent named by its document path rather
    /// than by a node: what a move needs, since removing the moved widget
    /// renumbers the tree before the destination is written.
    fn put_at(&self, path: &[Step<'_>], at: usize, text: &str) -> Option<String> {
        crate::clip::put_into(&self.text, path, at, text)
    }

    /// Move widget `id` to be child number `at` of `into`, keeping it
    /// selected and where it was on screen.
    ///
    /// `at` counts the destination's children as they are *before* the move;
    /// the renumbering that taking the widget out causes is corrected here.
    pub(crate) fn move_node(&mut self, id: NodeId, into: NodeId, at: usize) -> bool {
        let Some(tree) = self.preview.tree.as_ref() else {
            return false;
        };
        let Some(src) = tree.document_path(id) else {
            self.status = "The document root cannot be moved".into();
            return false;
        };
        let Some((si, list)) = src.split_last() else {
            self.status = "The document root cannot be moved".into();
            return false;
        };
        if id == into || crate::is_inside(tree, into, id) {
            self.status = "A widget cannot be moved into itself".into();
            return false;
        }
        let Some(mut dst) = tree.document_path(into) else {
            self.status = "Nothing can sit beside the document root".into();
            return false;
        };
        let mut at = at;
        if dst.starts_with(list) {
            match dst.get(list.len()) {
                // The same list: an index past the source slides down one.
                None => at = at.saturating_sub(usize::from(at > *si)),
                // A parent later in the same list: its index slides down.
                Some(&d) if d > *si => dst[list.len()] -= 1,
                _ => {}
            }
        }

        // A rect is written relative to its parent's origin, so a widget
        // changing parent has to have one rewritten or it lands the distance
        // between the two parents away from where the author left it -- which
        // for a panel anywhere but the top left means off the scene entirely.
        // Moving inside one parent is a reorder and must not touch the text at
        // all, so that Raise and Lower stay byte-for-byte edits.
        let keep_place = (tree.get(id).and_then(|n| n.parent) != Some(into))
            .then(|| {
                let abs = tree.absolute_rect(id)?;
                let anchor = tree.absolute_rect(into)?.origin;
                Some(rect_text(copilot::Rect::new(
                    abs.origin.x - anchor.x,
                    abs.origin.y - anchor.y,
                    abs.size.w,
                    abs.size.h,
                )))
            })
            .flatten();

        let elem = doc_path(&src);
        let Some(span) = copilot::scene::locate(&self.text, &elem) else {
            self.status = "Could not find that widget in the text".into();
            return false;
        };
        let Some(moved) = self.text.get(span.start..span.end).map(str::to_owned) else {
            return false;
        };
        // Rewriting the rect in the widget's own source, before it is spliced
        // in, rather than as a second edit afterwards: one checkpoint, and the
        // document is never briefly holding a widget in the wrong place.
        let moved = match keep_place {
            Some(rect) => match copilot::scene::set(&moved, &[], "rect", &rect) {
                Some(text) => text,
                None => {
                    self.status = "Could not keep that widget where it was".into();
                    return false;
                }
            },
            None => moved,
        };
        self.checkpoint();
        let Some(without) = copilot::scene::remove(&self.text, &elem) else {
            self.status = "Could not move that widget".into();
            return false;
        };
        let kept = std::mem::replace(&mut self.text, without);
        let Some(text) = self.put_at(&doc_path(&dst), at, &moved) else {
            self.text = kept;
            self.status = "Could not move that widget there".into();
            return false;
        };
        self.text = text;
        self.dirty = true;
        self.reload();
        // The ids are new, but the moved widget sits at a known place.
        dst.push(at);
        let landed = self.preview.tree.as_ref().and_then(|t| node_at(t, &dst));
        self.selected = landed;
        self.extra.clear();
        self.reveal = landed.is_some();
        true
    }

    /// Move the selection into the sibling above it, or out beside its parent.
    ///
    /// With Raise and Lower these reach every position in the document from
    /// the keyboard.
    pub(crate) fn reparent(&mut self, inwards: bool) {
        let Some(id) = self.selected else {
            self.status = "Select a widget first".into();
            return;
        };
        let Some(tree) = self.preview.tree.as_ref() else {
            return;
        };
        let Some(parent) = tree.get(id).and_then(|n| n.parent) else {
            return;
        };
        let target = if inwards {
            let Some(prev) = tree
                .index_in_parent(id)
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| tree.get(parent)?.children.get(i).copied())
            else {
                self.status = "Nothing above it to go into".into();
                return;
            };
            let count = tree.get(prev).map_or(0, |n| n.children.len());
            (prev, count)
        } else {
            // The tree's own root is a frame, not a widget the file declares,
            // and a document has exactly one root object. A child of it has
            // nowhere further out to go.
            let Some(gp) = tree
                .get(parent)
                .and_then(|n| n.parent)
                .filter(|&g| g != copilot::widget::ROOT)
            else {
                self.status = "Already at the top level".into();
                return;
            };
            let after = tree.index_in_parent(parent).map_or(0, |i| i + 1);
            (gp, after)
        };
        if self.move_node(id, target.0, target.1) {
            self.status = if inwards {
                "moved inwards"
            } else {
                "moved outwards"
            }
            .into();
        }
    }

    /// Move the selection `by` places within its parent's child list, which
    /// is draw order: later children are drawn on top.
    pub(crate) fn reorder_selected(&mut self, by: isize) {
        let Some((slot, idx)) = self.selected_slot() else {
            self.status = "Select a widget first".into();
            return;
        };
        let count = self
            .preview
            .tree
            .as_ref()
            .and_then(|t| {
                let node = t.get(self.selected?)?;
                Some(t.get(node.parent?)?.children.len())
            })
            .unwrap_or(0);
        if count == 0 {
            self.status = "Nothing to reorder".into();
            return;
        }
        let want = (idx as isize + by).clamp(0, count as isize - 1) as usize;
        if want == idx {
            self.status = if by < 0 {
                "already at the back".into()
            } else {
                "already at the front".into()
            };
            return;
        }

        let mut elem = slot.clone();
        elem.push(Step::Index(idx));
        let Some(span) = copilot::scene::locate(&self.text, &elem) else {
            self.status = "Could not find that widget in the text".into();
            return;
        };
        let Some(moved) = self.text.get(span.start..span.end).map(str::to_owned) else {
            self.status = "Could not read that widget from the text".into();
            return;
        };
        self.checkpoint();
        // Removed before inserted, so the destination index is counted in the
        // list without the element; the other order lands a widget travelling
        // forwards one place short.
        let Some(without) = copilot::scene::remove(&self.text, &elem) else {
            self.status = "Could not move that widget".into();
            return;
        };
        match copilot::scene::insert(&without, &slot, want, &moved) {
            Some(t) => {
                self.text = t;
                self.selected = None;
                self.dirty = true;
                self.reload();
                self.status = format!("Moved to {} of {count}", want + 1);
            }
            None => self.status = "Could not move that widget".into(),
        }
    }

    /// Save to the document's path, asking for one if it has none.
    pub(crate) fn save(&mut self) {
        let Some(p) = self.path.clone() else {
            self.save_as();
            return;
        };
        if self.rig.is_none() && crate::starter::is_unpacked(&p) {
            self.save_as();
            return;
        }
        self.write_scene(&p);
    }

    /// Write the scene to `p`, returning whether it was written.
    ///
    /// The document's path changes only once the write has succeeded. Saved to
    /// another folder, the files the scene names go with it.
    pub(crate) fn write_scene(&mut self, p: &std::path::Path) -> bool {
        // Refuse to write a file that will not load. An editor that saves
        // broken text has destroyed the only good copy.
        if self.preview.error.is_some() {
            self.status = "Not saved: fix the errors in Scene source first.".into();
            return false;
        }
        match std::fs::write(p, &self.text) {
            Ok(()) => {
                let left = match self.path.replace(p.to_path_buf()) {
                    Some(from) if from.parent() != p.parent() => {
                        crate::assets::carry(&self.text, &from, p)
                    }
                    _ => Vec::new(),
                };
                self.dirty = false;
                self.status = if left.is_empty() {
                    format!("Saved {}", p.display())
                } else {
                    format!("Saved {}, but not {}", p.display(), left.join(", "))
                };
                true
            }
            Err(e) => {
                self.status = format!("Could not save {}: {e}", p.display());
                false
            }
        }
    }

    /// Ask where to save. With a rig open this exports a copy, because the
    /// rig names its scenes by file.
    pub(crate) fn save_as(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(
                self.path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Untitled.scene".into()),
            )
            .add_filter("Scene", &["scene", "json"])
            .save_file()
        {
            if self.rig.is_some() {
                self.export_scene_copy(&p);
            } else {
                self.write_scene(&p);
            }
        } else {
            self.status = "Not saved.".into();
        }
    }

    /// Reformat the buffer through the crate's own writer.
    ///
    /// Destroys comments, which is why it is a button rather than something
    /// that happens on save.
    pub(crate) fn tidy(&mut self) {
        match copilot::scene::parse(&self.text) {
            Ok(v) => {
                self.checkpoint();
                self.text = copilot::scene::to_string(&v);
                self.dirty = true;
                self.reload();
                self.status = "Reformatted (comments were dropped)".into();
            }
            Err(e) => self.status = format!("Cannot reformat: {e:?}"),
        }
    }
}

/// The document path of a chain of child indices, in the format's own terms:
/// the root object, then one `children` array and one index per level.
pub(crate) fn doc_path(indices: &[usize]) -> Vec<Step<'static>> {
    let mut path = vec![Step::Key("root")];
    for &i in indices {
        path.push(Step::Key("children"));
        path.push(Step::Index(i));
    }
    path
}

/// The node at a chain of child indices from the document root.
pub(crate) fn node_at(tree: &copilot::widget::Tree, indices: &[usize]) -> Option<NodeId> {
    let mut id = *tree.get(copilot::widget::ROOT)?.children.first()?;
    for &i in indices {
        id = *tree.get(id)?.children.get(i)?;
    }
    Some(id)
}
