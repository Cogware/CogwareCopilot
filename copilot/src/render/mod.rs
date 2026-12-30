// SPDX-License-Identifier: GPL-3.0-only
//! Turning a scene into pixels.
//!
//! The renderer is deliberately thin: [`damage`] decides *what* to repaint and
//! the rasteriser decides *how*, but neither knows where the pixels end up —
//! that is [`crate::Surface`]'s job.

use crate::asset::{AnimTable, ImageTable};
use crate::font::Font;

/// Everything drawing needs besides the tree itself.
///
/// Bundled because the alternative is a signature that grows by one argument
/// every time the scene format learns a new kind of asset, and every call site
/// in the crate changing with it.
#[derive(Clone, Copy)]
pub struct Resources<'a> {
    /// Still images the scene referenced.
    pub images: &'a ImageTable,
    /// Animations the scene referenced.
    pub anims: &'a AnimTable,
    /// The font text is drawn in unless a widget names another.
    pub font: &'a Font<'a>,
    /// The fonts the scene listed for itself, in the order it listed them.
    /// One that could not be loaded is the host's own in its place.
    pub fonts: &'a [Font<'a>],
    /// The rig's menus, which a `menu` widget shows one of by name.
    pub menus: &'a [crate::menu::Menu],
}

pub mod aa;
pub mod bake;
pub mod compose;
mod corner;
mod cover;
mod cut;
pub mod damage;
pub mod draw;
pub mod drum;
pub mod fps;
pub mod frame;
pub mod gauge;
mod glow;
pub mod gradient;
pub mod grid;
pub mod lean;
pub mod mech;
pub mod menu;
pub mod metal;
pub mod needle;
mod outline;
mod pages;
pub mod picture;
pub mod plot;
mod pool;
pub mod radio;
pub mod raster;
mod reflect;
pub mod reverted;
pub mod scale;
pub mod segbar;
pub mod segment;
pub mod shadow;
pub mod shape;
mod stroke;
mod sunk;
pub mod sweep;
pub mod symbol;
pub mod transition;
mod turn;
pub mod update;

pub use bake::{release_faces, upload_faces};
pub use compose::{compose, compose_all, compose_moved};
pub use damage::Damage;
pub use draw::draw_kind;
pub use frame::{frame, release_assets, upload_assets};
pub use gauge::{Numerals, numerals, ruler, scale};
pub use gradient::gradient;
pub use grid::grid;
pub use menu::menu;
pub use needle::{Needle, needle};
pub use pages::{MOST_PAGES, Pages};
pub use picture::{blit, image};
pub use plot::{ChartStyle, chart, polygon, polyline};
pub use raster::{clip, fill_rect, stroke_rect};
pub use scale::scale_nearest;
pub use segbar::seg_bar;
pub use segment::{readout, seven_seg};
pub use shape::{circle, disc, line};
pub use transition::{Edge, Transition, transition};
