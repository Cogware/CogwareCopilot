// SPDX-License-Identifier: GPL-3.0-only
//! How much of a widget shows through, for one that comes and goes slowly.
//!
//! Not the widget's own state: it belongs to whatever is bringing the
//! widget in or taking it out, and most trees have nothing faded at all.

use alloc::vec::Vec;

use super::{NodeId, Tree};

/// The widgets drawn fainter than their file says.
#[derive(Clone, Debug, Default)]
pub struct Fades(Vec<(NodeId, u8)>);

impl Tree {
    /// Draw `id` and what it holds at `opacity` out of 255, taken towards
    /// the fill of the panel behind it; at zero it is not drawn at all.
    ///
    /// What it holds is faded only inside its own rectangle.
    pub fn set_opacity(&mut self, id: NodeId, opacity: u8) -> Option<()> {
        self.get(id)?;
        if self.opacity(id) == opacity {
            return Some(());
        }
        match self.fades.0.iter().position(|(faded, _)| *faded == id) {
            Some(at) if opacity == 255 => drop(self.fades.0.swap_remove(at)),
            Some(at) => self.fades.0[at].1 = opacity,
            None => self.fades.0.push((id, opacity)),
        }
        self.touch(id)
    }

    /// How much of `id` shows, out of 255: all of it unless
    /// [`Self::set_opacity`] has said otherwise.
    #[must_use]
    pub fn opacity(&self, id: NodeId) -> u8 {
        self.fades
            .0
            .iter()
            .find(|(faded, _)| *faded == id)
            .map_or(255, |(_, opacity)| *opacity)
    }
}
