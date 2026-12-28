// SPDX-License-Identifier: GPL-3.0-only
//! The tell-tale symbols a lamp can carry.
//!
//! Only the names live here; the outlines are the renderer's, in
//! [`crate::render::symbol`]. Beside them is what else is printed on a lamp:
//! words, an outline round it, and a shape of its own in place of its box.

use alloc::string::String;
use alloc::vec::Vec;

use crate::Color;

use super::outline::Outline;

/// An open line that is part of a lamp's own shape and lights with it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stroke {
    /// The points it runs through, as fractions of the lamp's box.
    pub points: Vec<(f32, f32)>,
    /// How thick it is, in pixels.
    pub width: u32,
}

/// What a lamp carries besides a built-in symbol, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Print {
    /// Words printed on the lamp, under its symbol if it has one. Empty
    /// prints none.
    pub legend: String,
    /// The legend's font, as [`crate::font::pick`] numbers them.
    pub font: u32,
    /// Integer magnification of the legend. 0 and 1 are the font's own size.
    pub scale: u8,
    /// Whether the symbol's solid parts are drawn as outlines.
    pub hollow: bool,
    /// How large the symbol is against the largest that fits, up to 1.0. 0
    /// is as large as fits.
    pub symbol_scale: f32,
    /// How thick an outline is drawn, in pixels: a hollow symbol's and the
    /// border's.
    pub stroke: u32,
    /// The colour of an outline printed round the symbol or the lamp's own
    /// shape, which stays as it is whether the lamp is lit or not.
    pub border: Option<Color>,
    /// Pixels left dark between the border and the lit body inside it. 0
    /// lights the body out to the border's own edge.
    pub gap: u32,
    /// The lamp's own shape in place of its box: an outline, or the box
    /// with its corners rounded.
    pub shape: Outline,
    /// How many points each outline of the shape has when it is drawn
    /// from several, which `shape` then holds
    /// [`joined`](super::outline::joined) into one path. Empty for a shape
    /// of one outline.
    pub parts: Vec<usize>,
    /// Lines drawn over those outlines, or alone. A lamp with any and no
    /// outline is only its lines, not its box.
    pub strokes: Vec<Stroke>,
}

impl Print {
    /// The points of each outline the lamp's own shape is drawn from: one
    /// for a single outline, none for a lamp that is its box.
    pub fn outlines(&self) -> impl Iterator<Item = &[(f32, f32)]> {
        let points = &self.shape.points[..];
        let whole = (self.parts.is_empty() && !self.shape.is_box()).then_some(points);
        let mut from = 0;
        let several = self.parts.iter().filter_map(move |&n| {
            // Each is followed in the path by its own first point again.
            let part = points.get(from..from + n);
            from += n + 1;
            part
        });
        whole.into_iter().chain(several)
    }

    /// Whether the body fills the lamp's box, having no shape of its own.
    #[must_use]
    pub fn fills_box(&self) -> bool {
        self.shape.is_box() && self.strokes.is_empty()
    }

    /// Whether the lamp is a bare rectangle as far as this goes.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.legend.is_empty() && self.border.is_none() && self.fills_box() && !self.shape.is_cut()
    }
}

/// A dashboard symbol, drawn square in the middle of its lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// An arrow pointing left.
    TurnLeft,
    /// An arrow pointing right.
    TurnRight,
    /// A hollow triangle, as on a hazard switch.
    Hazard,
    /// A triangle with an exclamation mark.
    Warning,
    /// A headlamp with level rays: main beam.
    HighBeam,
    /// A headlamp with rays slanting down: dipped beam.
    LowBeam,
    /// An exclamation mark in a circle between two arcs: the brake system.
    Brake,
    /// A `P` in a circle between two arcs: the parking brake.
    ParkingBrake,
    /// A battery with its two terminals: the charging system.
    Battery,
    /// An oil can with a drop at its spout: oil pressure.
    Oil,
    /// An engine block in outline: the engine management lamp.
    Engine,
    /// A thermometer standing in liquid: coolant temperature.
    Coolant,
    /// A fuel pump.
    Fuel,
    /// A seated figure with a belt across it.
    Seatbelt,
    /// A car seen from the front with both doors open.
    Door,
    /// A windscreen with a jet of water on it.
    Washer,
    /// A bulb with an exclamation mark in it: a lamp that has failed.
    Bulb,
    /// A headlamp whose slanting rays cross a wavy line: front fog lamps.
    Fog,
    /// A lamp facing right whose level rays cross a wavy line: the rear fog lamp.
    RearFog,
    /// A speedometer with an arrow at its rim: cruise control.
    Cruise,
    /// The letters ABS in a circle between two arcs.
    Abs,
}

impl Symbol {
    /// Every symbol, in the order a picker should list them.
    pub const ALL: &'static [Symbol] = &[
        Self::TurnLeft,
        Self::TurnRight,
        Self::Hazard,
        Self::Warning,
        Self::HighBeam,
        Self::LowBeam,
        Self::Brake,
        Self::ParkingBrake,
        Self::Battery,
        Self::Oil,
        Self::Engine,
        Self::Coolant,
        Self::Fuel,
        Self::Seatbelt,
        Self::Door,
        Self::Washer,
        Self::Bulb,
        Self::Fog,
        Self::RearFog,
        Self::Cruise,
        Self::Abs,
    ];

    /// Parse the name a scene file uses.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.name() == name)
    }

    /// The name a scene file uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TurnLeft => "turn_left",
            Self::TurnRight => "turn_right",
            Self::Hazard => "hazard",
            Self::Warning => "warning",
            Self::HighBeam => "high_beam",
            Self::LowBeam => "low_beam",
            Self::Brake => "brake",
            Self::ParkingBrake => "parking_brake",
            Self::Battery => "battery",
            Self::Oil => "oil",
            Self::Engine => "engine",
            Self::Coolant => "coolant",
            Self::Fuel => "fuel",
            Self::Seatbelt => "seatbelt",
            Self::Door => "door",
            Self::Washer => "washer",
            Self::Bulb => "bulb",
            Self::Fog => "fog",
            Self::RearFog => "rear_fog",
            Self::Cruise => "cruise",
            Self::Abs => "abs",
        }
    }
}
