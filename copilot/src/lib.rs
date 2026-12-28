// SPDX-License-Identifier: GPL-3.0-only
#![no_std]
#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

//! A retained-mode graphics toolkit for embedded and bare-metal targets.
//!
//! A scene is a tree of widgets that persists between frames, and a frame costs
//! only the rectangles that changed. The crate owns no pixels, files, clock or
//! executor: it draws through [`Surface`], takes assets as byte slices and is
//! advanced by [`anim::Animator::tick`] with a microsecond count the caller
//! supplies. Its one dependency, [`cogware_can`], is the gauge table a scene
//! binds to, so a scene naming a gauge that does not exist fails to build.

extern crate alloc;

pub use cogware_can;

#[cfg(test)]
mod banks;
mod textbuf;

pub mod anim;
pub mod asset;
pub mod board;
pub mod color;
pub mod font;
pub mod geom;
pub mod gpio;
pub mod input;
pub mod menu;
pub mod render;
pub mod rig;
pub mod scene;
pub mod surface;
pub mod surface_mem;
pub mod trig;
pub mod widget;

pub use color::Color;
pub use geom::{Point, Rect, Size};
pub use input::{Axis, Dir, Gesture, Recognizer, Touch};
pub use render::Damage;
pub use surface::{Caps, PixelFormat, Primitive, Surface, TextureId};
pub use surface_mem::MemorySurface;
pub use widget::{Kind, Node, NodeId, Tree};
