// SPDX-License-Identifier: GPL-3.0-only
//! What the glass shows back to a finger.
//!
//! A button under a finger and the tab of the page on show are both drawn a
//! little lighter. Neither is the widget's own state: one belongs to the
//! touch in progress and the other to a pager somewhere else in the tree.

use alloc::vec::Vec;

use super::{NodeId, Tree};

/// How far towards white a pressed widget's fill is taken, out of 255.
pub const PRESSED: u8 = 96;
/// How far the tab of the page on show is taken.
pub const CURRENT: u8 = 44;

/// The widgets drawn lighter than their file says.
#[derive(Clone, Debug, Default)]
pub struct Feedback {
    pressed: Option<NodeId>,
    current: Vec<NodeId>,
}

impl Tree {
    /// Say which widget a finger is on, or that none is.
    pub fn set_pressed(&mut self, id: Option<NodeId>) {
        let was = core::mem::replace(&mut self.feedback.pressed, id);
        if was != id {
            for changed in [was, id].into_iter().flatten() {
                self.touch(changed);
            }
        }
    }

    /// Say which widgets are the tabs of pages now on show.
    pub fn set_current(&mut self, ids: &[NodeId]) {
        if self.feedback.current == ids {
            return;
        }
        let was = core::mem::replace(&mut self.feedback.current, ids.to_vec());
        for changed in was.iter().chain(ids) {
            self.touch(*changed);
        }
    }

    /// How far towards white `id` is drawn, out of 255: zero for a widget
    /// nothing is pointing at.
    #[must_use]
    pub fn lift(&self, id: NodeId) -> u8 {
        if self.feedback.pressed == Some(id) {
            PRESSED
        } else if self.feedback.current.contains(&id) {
            CURRENT
        } else {
            0
        }
    }
}
