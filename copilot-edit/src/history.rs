// SPDX-License-Identifier: GPL-3.0-only
//! Undo and redo: whole-document snapshots, one per gesture.
//!
//! Snapshots rather than inverse operations, because a scene file is a few
//! kilobytes and an inverse that is wrong corrupts the document silently.

use copilot::widget::NodeId;

use crate::App;
use crate::canvas::Gesture;

/// How many snapshots are kept before the oldest is dropped.
pub(crate) const UNDO_LIMIT: usize = 256;

impl App {
    /// Record `before` so the next edit can be undone back to it.
    ///
    /// A repeat of the last snapshot is dropped, and a new edit clears redo:
    /// the future it led to no longer exists.
    fn push_undo(&mut self, before: String) {
        if self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
        self.redo.clear();
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Record the current text before a one-off command changes it.
    ///
    /// A continuing gesture goes through [`Self::begin_edit`] instead.
    pub(crate) fn checkpoint(&mut self) {
        let now = self.text.clone();
        self.push_undo(now);
        self.gesture = None;
    }

    /// Take an undo snapshot for an edit, unless the edit continues the
    /// gesture the last snapshot was taken for.
    pub(crate) fn begin_edit(&mut self, g: Option<Gesture>) {
        let now = self.text.clone();
        self.begin_edit_from(g, now);
    }

    /// [`Self::begin_edit`] for the source pane, where the text has already
    /// changed by the time the editor hears about it.
    pub(crate) fn begin_edit_from(&mut self, g: Option<Gesture>, before: String) {
        let same = g.is_some_and(|g| Some(g.id) == self.gesture);
        if !same {
            self.push_undo(before);
        }
        self.gesture = g.filter(|g| !g.ends).map(|g| g.id);
    }

    /// Step back to the previous snapshot.
    pub(crate) fn undo(&mut self) {
        let Some(prev) = self.undo.pop() else {
            self.status = "Nothing to undo".into();
            return;
        };
        let before = self.selection_paths();
        self.redo.push(core::mem::replace(&mut self.text, prev));
        self.after_history_step(&before);
        self.status = "Undone".into();
    }

    /// Step forward to the snapshot the last undo left.
    pub(crate) fn redo(&mut self) {
        let Some(next) = self.redo.pop() else {
            self.status = "Nothing to redo".into();
            return;
        };
        let before = self.selection_paths();
        self.undo.push(core::mem::replace(&mut self.text, next));
        self.after_history_step(&before);
        self.status = "Redone".into();
    }

    /// Rebuild after an undo or redo, keeping the selection where it still
    /// means the same widgets.
    ///
    /// A widget is kept when it is still at the same place in the document;
    /// anything the step renumbered is let go, since a stale id would name a
    /// different widget.
    fn after_history_step(&mut self, before: &[(NodeId, Vec<usize>)]) {
        self.gesture = None;
        self.dirty = true;
        self.reload();
        let Some(t) = self.preview.tree.as_ref() else {
            return;
        };
        let still = |id: NodeId| {
            before
                .iter()
                .any(|(b, p)| *b == id && t.document_path(id).as_ref() == Some(p))
        };
        self.extra.retain(|&id| still(id));
        if self.selected.is_some_and(|id| !still(id)) {
            self.selected = None;
        }
    }

    /// Where each selected widget sits in the document.
    fn selection_paths(&self) -> Vec<(NodeId, Vec<usize>)> {
        let Some(t) = self.preview.tree.as_ref() else {
            return Vec::new();
        };
        self.members()
            .into_iter()
            .filter_map(|id| Some((id, t.document_path(id)?)))
            .collect()
    }
}
