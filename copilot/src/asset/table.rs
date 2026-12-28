// SPDX-License-Identifier: GPL-3.0-only
//! The images a scene refers to, and how they get there.
//!
//! A scene cannot load its own assets, so it lists the images it wants by path
//! and the host decodes whichever bytes it can into an [`ImageTable`]. Widgets
//! refer to entries by index, which shares one decode between widgets, keeps
//! [`Kind`] cheap to clone, and lets the table be built once into memory that
//! is never reallocated.
//!
//! [`Kind`]: crate::widget::Kind

use alloc::string::String;
use alloc::vec::Vec;

use super::gif::{Animation, DEFAULT_DELAY_US, Frame};
use crate::Color;

/// What a placeholder is painted in: a colour no scene uses by accident.
const MISSING: Color = Color::rgb(255, 0, 255);

/// A decoded image, ready to blit.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Width in pixels. `pixels.len()` is always `width * height`.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Row-major RGBA pixels from the top left.
    pub pixels: Vec<Color>,
}

impl Image {
    /// Build an image, or `None` if the pixel count does not match the
    /// dimensions. Every blit assumes that invariant holds.
    #[must_use]
    pub fn new(width: u32, height: u32, pixels: Vec<Color>) -> Option<Self> {
        let want = (width as usize).checked_mul(height as usize)?;
        if want == 0 || pixels.len() != want {
            return None;
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// A magenta placeholder for an image the host could not supply, so a wrong
    /// path is visible rather than transparent.
    #[must_use]
    pub fn missing() -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: alloc::vec![MISSING],
        }
    }
}

/// Every image a scene can draw, indexed by the number its widgets use.
#[derive(Clone, Debug, Default)]
pub struct ImageTable {
    images: Vec<Image>,
}

impl ImageTable {
    /// An empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self { images: Vec::new() }
    }

    /// Append an image, returning the index widgets should use for it.
    pub fn push(&mut self, image: Image) -> u32 {
        let id = self.images.len() as u32;
        self.images.push(image);
        id
    }

    /// Append a placeholder, so indices still line up with the scene's list
    /// when a load fails.
    pub fn push_missing(&mut self) -> u32 {
        self.push(Image::missing())
    }

    /// Look up an image, or `None` if the index is out of range.
    #[must_use]
    pub fn get(&self, index: u32) -> Option<&Image> {
        self.images.get(index as usize)
    }

    /// How many images the table holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Whether the table holds no images.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

/// Every decoded animation a scene can play, indexed as its widgets refer to it.
#[derive(Clone, Debug, Default)]
pub struct AnimTable {
    anims: Vec<Animation>,
}

impl AnimTable {
    /// An empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self { anims: Vec::new() }
    }

    /// Append an animation, returning the index widgets should use.
    pub fn push(&mut self, anim: Animation) -> u32 {
        let id = self.anims.len() as u32;
        self.anims.push(anim);
        id
    }

    /// Append a one-frame placeholder, so indices stay aligned when a load
    /// fails.
    pub fn push_missing(&mut self) -> u32 {
        self.push(Animation {
            width: 1,
            height: 1,
            frames: alloc::vec![Frame {
                pixels: alloc::vec![MISSING],
                delay_us: DEFAULT_DELAY_US,
            }],
        })
    }

    /// Look up an animation.
    #[must_use]
    pub fn get(&self, index: u32) -> Option<&Animation> {
        self.anims.get(index as usize)
    }

    /// How many animations the table holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.anims.len()
    }

    /// Whether the table is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.anims.is_empty()
    }
}

/// A built scene: the widget tree, plus the assets it still needs.
#[derive(Clone, Debug)]
pub struct Scene {
    /// The widget tree, ready to compose.
    pub tree: crate::widget::Tree,
    /// Animations the scene declared, ready to be ticked.
    pub anims: crate::anim::Animator,
    /// Animation paths the scene asked for, in the order widgets index them.
    pub anim_requests: Vec<String>,
    /// Image paths the scene asked for, in the order widgets index them. Opaque
    /// strings: the crate has no idea what a path looks like on the host.
    pub requests: Vec<String>,
    /// Font atlas paths the scene asked for, in the order its labels number
    /// them, after the host's own font and the compiled-in ones.
    pub font_requests: Vec<String>,
    /// Widgets bound to gauges, in document order, already resolved against the
    /// gauge table.
    pub bindings: Vec<crate::scene::Binding>,
    /// What each of those widgets was authored showing, for when its reading
    /// goes away.
    pub(crate) rests: Vec<crate::scene::bind::Rest>,
    /// Widgets a finger can press, in document order, already resolved against
    /// the tree.
    pub hotspots: Vec<crate::scene::Hotspot>,
    /// The CAN node address of the display this scene is for, if it says.
    /// `0x00` and `0xFF` never appear here: the bus reserves them.
    pub node: Option<u8>,
    /// The outline of the panel: rectangular, or round like a 480x480 gauge.
    pub shape: crate::scene::Shape,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_must_match_its_dimensions() {
        assert!(Image::new(2, 2, alloc::vec![Color::WHITE; 4]).is_some());
        assert!(Image::new(2, 2, alloc::vec![Color::WHITE; 3]).is_none());
        assert!(Image::new(2, 2, alloc::vec![Color::WHITE; 5]).is_none());
    }

    #[test]
    fn a_zero_dimension_image_is_rejected() {
        assert!(Image::new(0, 4, alloc::vec![]).is_none());
        assert!(Image::new(4, 0, alloc::vec![]).is_none());
    }

    #[test]
    fn an_absurd_size_does_not_overflow() {
        assert!(Image::new(u32::MAX, u32::MAX, alloc::vec![]).is_none());
    }

    #[test]
    fn indices_are_handed_out_in_order() {
        let mut t = ImageTable::new();
        let a = t.push(Image::new(1, 1, alloc::vec![Color::WHITE]).unwrap());
        let b = t.push(Image::new(1, 1, alloc::vec![Color::BLACK]).unwrap());
        assert_eq!((a, b), (0, 1));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn a_placeholder_keeps_later_indices_aligned() {
        // The bug this prevents: skipping a failed load shifts every
        // subsequent image, so widgets quietly draw the wrong picture.
        let mut t = ImageTable::new();
        t.push_missing();
        let second = t.push(Image::new(1, 1, alloc::vec![Color::WHITE]).unwrap());
        assert_eq!(second, 1);
        assert_eq!(t.get(0), Some(&Image::missing()));
    }

    #[test]
    fn an_out_of_range_index_yields_nothing() {
        let t = ImageTable::new();
        assert!(t.get(0).is_none());
        assert!(t.get(u32::MAX).is_none());
    }
}
