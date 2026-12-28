// SPDX-License-Identifier: GPL-3.0-only
//! A rig open in the editor: every display on the bus, side by side, with
//! one of them being edited.
//!
//! The editor's document state sits on [`App`] and every command reads it as
//! the one document, so the displays not being edited are parked here as
//! [`Doc`]s and switching swaps one in and the current one out. A mode switch
//! reopens every display's file, so it asks before dropping unsaved work.

use std::path::{Path, PathBuf};

use copilot::rig::Rig;

use crate::App;
use crate::preview::Preview;

/// One display's document while another is the one being edited: the fields
/// `App` keeps for the active document. Selection and gestures do not travel.
pub(crate) struct Doc {
    /// Where it was read from, and where Save puts it.
    pub path: Option<PathBuf>,
    /// The scene file, as text.
    pub text: String,
    /// Whether the text differs from the file.
    pub dirty: bool,
    /// The scene as last built from the text.
    pub preview: Preview,
    /// Texts to go back to.
    pub undo: Vec<String>,
    /// Texts undone, to go forward to again.
    pub redo: Vec<String>,
    /// The GPU copy of the last frame drawn, kept across frames so a display
    /// that did not change is not re-uploaded.
    pub texture: Option<egui::TextureHandle>,
}

impl Doc {
    /// An empty slot: the shape the active display's slot has while its
    /// state is on `App`.
    fn parked() -> Self {
        Self {
            path: None,
            text: String::new(),
            dirty: false,
            preview: Preview::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            texture: None,
        }
    }

    /// Read `path` into a document for the display at `node`.
    ///
    /// A file that cannot be read, or that names a different node, still gets
    /// a document with the reason in its preview's error, so the rest of the
    /// rig opens and the problem shows where it is.
    pub(crate) fn open(path: PathBuf, node: u8) -> Self {
        let mut doc = Self::parked();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                doc.preview.load(&text, &parent_of(&path));
                doc.text = text;
                if let Some(said) = doc.preview.node.filter(|&n| n != node) {
                    doc.preview.error = Some(format!(
                        "{}: the scene says node 0x{said:02X}, the rig says 0x{node:02X}",
                        path.display()
                    ));
                }
            }
            Err(e) => doc.preview.error = Some(format!("cannot read {}: {e}", path.display())),
        }
        doc.path = Some(path);
        doc
    }
}

/// A rig and the documents of its displays, in the mode being looked at.
pub(crate) struct RigSession {
    /// What the rig file says.
    pub rig: Rig,
    /// The rig file's own text, kept so a mode edit splices it: rewriting a
    /// hand-written file from the parsed `Rig` would lose its comments.
    pub text: String,
    /// The rig file itself. Scene paths resolve against its directory.
    pub path: PathBuf,
    /// The mode every display is showing.
    pub mode: usize,
    /// One per display, in rig order. The active display's slot is parked
    /// and empty; its state is on `App`.
    pub docs: Vec<Doc>,
    /// Which display is being edited.
    pub active: usize,
}

impl RigSession {
    /// The directory scene paths are relative to.
    pub(crate) fn dir(&self) -> PathBuf {
        parent_of(&self.path)
    }

    /// The file display `i` shows in the current mode.
    fn scene_path(&self, i: usize) -> Option<PathBuf> {
        self.scene_path_in(i, self.mode)
    }

    /// The file display `i` shows in mode `mode`.
    pub(crate) fn scene_path_in(&self, i: usize, mode: usize) -> Option<PathBuf> {
        let d = self.rig.displays.get(i)?;
        Some(self.dir().join(d.scenes.get(mode)?))
    }

    /// The display being edited.
    pub fn display(&self) -> &copilot::rig::Display {
        &self.rig.displays[self.active]
    }

    /// The name of the mode being looked at.
    pub fn mode_name(&self) -> &str {
        &self.rig.modes[self.mode]
    }

    /// Whether any parked document has unsaved changes.
    fn any_parked_dirty(&self) -> bool {
        self.docs.iter().any(|d| d.dirty)
    }
}

impl App {
    /// Open a rig: every display in its first mode, the first one editable.
    /// A rig that cannot be read or parsed leaves the current document alone.
    pub(crate) fn open_rig(&mut self, path: PathBuf) {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Cannot read {}: {e}", path.display());
                return;
            }
        };
        let rig = match copilot::rig::parse(&text) {
            Ok(r) => r,
            Err(e) => {
                self.status = format!("{} is not a rig: {e:?}", path.display());
                return;
            }
        };
        let mut session = RigSession {
            rig,
            text,
            path,
            mode: 0,
            docs: Vec::new(),
            active: 0,
        };
        session.docs = (0..session.rig.displays.len())
            .map(|i| Self::doc_for(&session, i))
            .collect();
        // The first display's document becomes the one being edited, and its
        // slot is left parked.
        let first = std::mem::replace(&mut session.docs[0], Doc::parked());
        self.close_rig();
        self.take_doc(first);
        let n = session.rig.displays.len();
        let mode = session.mode_name().to_string();
        self.rig = Some(session);
        self.camera.fit();
        self.reload();
        self.status = format!("Opened a rig of {n} displays in {mode} mode");
    }

    /// The document display `i` shows in the session's mode.
    pub(crate) fn doc_for(session: &RigSession, i: usize) -> Doc {
        let node = session.rig.displays[i].node;
        match session.scene_path(i) {
            Some(p) => Doc::open(p, node),
            None => Doc::parked(),
        }
    }

    /// Make display `i` the one being edited, parking the current document
    /// in its slot. The selection is dropped: it names nodes of the old tree.
    pub(crate) fn activate(&mut self, i: usize) {
        let Some(mut session) = self.rig.take() else {
            return;
        };
        if i == session.active || i >= session.docs.len() {
            self.rig = Some(session);
            return;
        }
        let current = session.active;
        let parked = self.park_doc();
        session.docs[current] = parked;
        let next = std::mem::replace(&mut session.docs[i], Doc::parked());
        session.active = i;
        self.drop_selection();
        self.take_doc(next);
        let name = session.display().name.clone();
        let node = session.display().node;
        self.rig = Some(session);
        self.reload();
        self.status = format!("Editing {name} (node 0x{node:02X})");
    }

    /// Show every display in mode `m`. With unsaved work the switch is left
    /// pending as a question for [`App::switch_prompt`] instead.
    pub(crate) fn set_mode(&mut self, m: usize) {
        let Some(session) = self.rig.as_ref() else {
            return;
        };
        if m == session.mode || m >= session.rig.modes.len() {
            return;
        }
        if self.dirty || session.any_parked_dirty() {
            self.switching = Some(m);
            return;
        }
        self.swap_to_mode(m);
    }

    /// Show every display in mode `m`, re-reading every document from disk.
    /// Unsaved work is lost, so callers settle that first.
    pub(crate) fn swap_to_mode(&mut self, m: usize) {
        let Some(mut session) = self.rig.take() else {
            return;
        };
        if m >= session.rig.modes.len() {
            self.rig = Some(session);
            return;
        }
        session.mode = m;
        for i in 0..session.docs.len() {
            if i == session.active {
                let doc = Self::doc_for(&session, i);
                self.drop_selection();
                self.take_doc(doc);
            } else {
                session.docs[i] = Self::doc_for(&session, i);
            }
        }
        let mode = session.mode_name().to_string();
        self.rig = Some(session);
        self.reload();
        self.status = format!("{mode} mode");
    }

    /// Save every display that has changes, the one being edited included.
    pub(crate) fn save_all(&mut self) {
        let active_dirty = self.dirty;
        if self.dirty || self.rig.is_none() {
            self.save();
        }
        let mut problems = if self.dirty {
            vec![self.status.clone()]
        } else {
            Vec::new()
        };
        let mut written = usize::from(active_dirty && !self.dirty);
        let Some(session) = self.rig.as_mut() else {
            return;
        };
        for doc in &mut session.docs {
            let (Some(p), true) = (&doc.path, doc.dirty) else {
                continue;
            };
            // The same refusal as Save: a file that will not load is not one
            // to write over the copy that did.
            if doc.preview.error.is_some() {
                problems.push(format!("{} has scene errors", p.display()));
                continue;
            }
            match std::fs::write(p, &doc.text) {
                Ok(()) => {
                    doc.dirty = false;
                    written += 1;
                }
                Err(e) => problems.push(format!("{}: {e}", p.display())),
            }
        }
        self.status = if !problems.is_empty() {
            format!(
                "Saved {written} scene(s), but some changes remain unsaved: {}",
                problems.join("; ")
            )
        } else if written > 0 {
            format!("Saved all {written} changed scene(s).")
        } else {
            "All scenes are already saved.".into()
        };
    }

    /// Forget the rig, keeping the document being edited as a plain scene.
    pub(crate) fn close_rig(&mut self) {
        self.rig = None;
        self.modes = None;
        self.pins_dialog = None;
        self.menus_dialog = None;
        self.switching = None;
        self.curve = None;
        self.document_epoch = self.document_epoch.wrapping_add(1);
        self.drop_selection();
    }

    /// The index of the display being edited, or `None` without a rig.
    pub(crate) fn active_display(&self) -> Option<usize> {
        self.rig.as_ref().map(|r| r.active)
    }

    /// Move the active document's state off `App` into a parked slot.
    pub(crate) fn park_doc(&mut self) -> Doc {
        Doc {
            path: self.path.take(),
            text: std::mem::take(&mut self.text),
            dirty: std::mem::take(&mut self.dirty),
            preview: std::mem::take(&mut self.preview),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
            texture: self.texture.take(),
        }
    }

    /// Make `doc` the active document.
    pub(crate) fn take_doc(&mut self, doc: Doc) {
        self.path = doc.path;
        self.text = doc.text;
        self.dirty = doc.dirty;
        self.preview = doc.preview;
        self.undo = doc.undo;
        self.redo = doc.redo;
        self.texture = doc.texture;
    }

    /// Clear everything that names a node of the tree being left.
    pub(crate) fn drop_selection(&mut self) {
        self.selected = None;
        self.extra.clear();
        self.hover = None;
        self.gesture = None;
        self.drag = None;
        self.group.clear();
        self.marquee = None;
    }
}

/// The directory `path` sits in, for resolving what a file names relative to itself.
fn parent_of(path: &Path) -> PathBuf {
    path.parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[cfg(test)]
mod tests;
