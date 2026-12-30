// SPDX-License-Identifier: GPL-3.0-only
//! What a widget draws.
//!
//! A closed enum rather than a trait, for the reasons in the module above.
//! Each variant carries only what drawing it needs; what an application
//! associates with a node it keeps itself, by [`super::Node::name`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::Color;

mod access;
pub mod bank;
mod damage;
pub mod drawn;
pub mod mech;
pub mod outline;
pub mod pointer;
pub mod readout;
pub mod reflection;
pub mod ruler;
mod style;
pub mod sweep;
pub mod symbol;

pub use damage::{MAX_READING_RECTS, MAX_SEGMENTS, lit_segments, mark_reach};
pub use style::{
    Accent, Align, BindTarget, Lights, NeedleShape, Newest, TrackShape, VAlign, Zone, unlit,
};

/// The drawable kinds of widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    /// A solid rectangle, or with nothing filled a group for its children.
    Panel {
        /// Fill colour. [`Color::TRANSPARENT`] draws nothing.
        background: Color,
    },
    /// A stack of pages, one of which is showing.
    ///
    /// Each child is a whole page; the pager draws nothing itself, and
    /// [`super::Tree::set_page`] turns it by which child it shows.
    Pager {
        /// Which child is showing, by index. Past the last child nothing is.
        page: u32,
        /// Which way the pages are ordered, and therefore which swipes turn
        /// them: a horizontal pager answers left and right.
        axis: crate::input::Axis,
        /// Whether turning past the last page comes back to the first.
        wrap: bool,
        /// Whether a swipe turns it, or goes to whatever encloses it.
        swipe: bool,
        /// Milliseconds a page takes to slide in when the pager turns; zero
        /// cuts straight to it.
        slide: u32,
    },
    /// A view onto one of the rig's menus.
    ///
    /// The menu itself lives in the rig, not here, so a setting survives a
    /// mode change; this only says where it is drawn and in what colours.
    Menu {
        /// Which of the rig's menus to show, by its `name`.
        menu: String,
        /// Colour of an item that is neither selected nor being edited.
        color: Color,
        /// Colour of the selected item.
        selected: Color,
        /// Colour of the selected item while its value is being changed.
        editing: Color,
        /// Integer magnification of the font, as [`Kind::Label`] uses.
        scale: u8,
        /// Height of a row in pixels, for a finger; zero is the text's own.
        row: u32,
        /// Whether every value has a minus and a plus beside it to press.
        steppers: bool,
    },
    /// A rectangle outline drawn just inside the node.
    Frame {
        /// Outline colour.
        color: Color,
        /// How thick the outline is, in pixels.
        width: u32,
        /// Corner radius in pixels. 0 is square.
        radius: u32,
    },
    /// A run of text in the current font.
    Label {
        /// The text to draw.
        text: String,
        /// Text colour.
        color: Color,
        /// Integer magnification, 1 for the font's own size.
        scale: u8,
        /// Where the text sits across the node's box.
        align: Align,
        /// Where the text sits down the node's box.
        valign: VAlign,
        /// Which font, as [`crate::font::pick`] numbers them. 0 is the host's.
        font: u32,
    },
    /// The rate the toolkit is drawing at, as text.
    ///
    /// Not a gauge binding, because nothing broadcasts a frame rate: `text`
    /// is maintained by [`crate::render::fps::show`], and only changes when
    /// the displayed number does.
    Fps {
        /// What is drawn. Replaced by each new measurement.
        text: String,
        /// Text colour.
        color: Color,
        /// Integer magnification, 1 for the font's own size.
        scale: u8,
        /// Where the text sits across the node's box.
        align: Align,
        /// Where the text sits down the node's box.
        valign: VAlign,
        /// Written after the number. A space in front of it is the caller's
        /// to include; empty leaves the bare figure.
        suffix: String,
    },
    /// A still image, by its index in the scene's image table.
    Image {
        /// Index into the scene's image table.
        image: u32,
    },
    /// A playing animation, referenced by the index the scene assigned it.
    Anim {
        /// Index into the scene's animation table.
        anim: u32,
        /// Frame currently shown.
        frame: u32,
        /// Whether time advances the frame.
        playing: bool,
        /// Playback rate. 1.0 is the file's own timing; 0.5 is half speed.
        /// Negative runs backwards.
        speed: f32,
        /// Microseconds accumulated towards the next frame.
        elapsed_us: u64,
    },
    /// A ring filled between two angles.
    ///
    /// Angles are degrees clockwise from twelve o'clock.
    Arc {
        /// Where the sweep begins, degrees clockwise from the top.
        start: i32,
        /// Where a full sweep would end. May be less than `start` to run anticlockwise.
        end: i32,
        /// Filled fraction of the sweep, 0.0 to 1.0.
        value: f32,
        /// Thickness of the ring in pixels.
        thickness: u32,
        /// Colour of the filled part.
        fill: Color,
        /// Colour of the rest of the sweep. Transparent leaves it unpainted.
        track: Color,
        /// Bands round the sweep, each colouring the fill from where it
        /// starts. Empty leaves the dial one colour.
        zones: Vec<Zone>,
        /// How many discrete segments the ring is cut into, or 0 to leave it
        /// smooth. The round version of a [`Kind::SegBar`].
        segments: u32,
        /// Degrees of dark between segments, never outside the sweep.
        /// Degrees rather than pixels, which would be wider at the outside
        /// of a thick ring than at the inside.
        gap: u32,
        /// Colour of the mark at the reading, or `None` for an evenly lit
        /// ring. On a smooth ring the mark is a band sitting at the reading.
        cursor: Option<Color>,
        /// How far round the mark reaches, in degrees. 0 sizes it for the
        /// dial: one segment on a cut ring, and on a smooth one a band as
        /// wide as the ring is thick.
        cursor_size: u32,
        /// Which segments the reading lights.
        lights: Lights,
    },
    /// A pointer swinging over a sweep.
    ///
    /// Shares its angle convention with [`Kind::Arc`].
    Needle {
        /// Where the sweep begins, degrees clockwise from the top.
        start: i32,
        /// Where the sweep ends. May be less than `start` to run anticlockwise.
        end: i32,
        /// Position along the sweep, 0.0 to 1.0.
        value: f32,
        /// Needle thickness in pixels.
        width: u32,
        /// Needle colour.
        color: Color,
        /// Radius of the disc covering the pivot. 0 draws no hub.
        hub: u32,
        /// What the pointer is drawn as.
        shape: NeedleShape,
        /// Width at the far end of a [`NeedleShape::Taper`]. 0 comes to a
        /// point.
        tip: u32,
        /// How far the pointer runs back past the pivot, as a counterweight
        /// does.
        tail: u32,
        /// How far out from the pivot the pointer begins, for one that floats
        /// round the rim of a dial with something else at its centre. A
        /// pointer that starts short of the pivot has no tail.
        inset: u32,
        /// How far the pointer reaches from the pivot. 0 reaches the rim.
        length: u32,
        /// The outline of a [`NeedleShape::Points`] pointer: each point is
        /// how far along the pointer and how far to its right, both as
        /// fractions of its length. Negative along is behind the pivot.
        points: Vec<(f32, f32)>,
        /// The picture a [`NeedleShape::Image`] pointer is, as an index into
        /// the scene's image table. Its top edge is the tip and its bottom
        /// edge the end of the tail, stretched to `width` across.
        image: u32,
        /// Where in that picture the pivot is, as fractions of its width and
        /// of its height from the top. `None` puts it on the centre line,
        /// `tail` up from the bottom edge; given, it decides the tail itself.
        pivot: Option<(f32, f32)>,
        /// The hub's colour.
        hub_color: Color,
        /// Radius of a second disc drawn over the hub. 0 draws none.
        cap: u32,
        /// The cap's colour.
        cap_color: Color,
    },
    /// Tick marks around a dial's rim.
    Scale {
        /// Where the sweep begins, degrees clockwise from the top.
        start: i32,
        /// Where the sweep ends.
        end: i32,
        /// How many marks, counting both ends.
        ticks: u32,
        /// Every Nth mark, counting from the first, is drawn major. 0 for none.
        major_every: u32,
        /// Minor tick length in pixels, measured inwards from the rim.
        length: u32,
        /// Minor tick thickness.
        width: u32,
        /// Minor tick colour.
        color: Color,
        /// Major tick colour.
        major_color: Color,
        /// Font magnification of the numbers printed inside the major
        /// ticks. 0 prints none.
        label_scale: u8,
        /// The number at the first tick.
        label_from: f32,
        /// The number at the last tick; the ones between are spaced evenly.
        label_to: f32,
        /// Pixels of clear glass between a major tick and its number.
        label_inset: u32,
        /// The numbers' colour.
        label_color: Color,
        /// Digits printed after the decimal point.
        label_decimals: u8,
    },
    /// A run of connected line segments through listed points.
    Line {
        /// Vertices, each `(x, y)` in 0.0..=1.0 from the box's top-left.
        points: Vec<(f32, f32)>,
        /// Stroke thickness in pixels.
        width: u32,
        /// Stroke colour, and the colour at the start of the ramp when
        /// [`color_to`](Self::Line::color_to) differs from it.
        color: Color,
        /// The colour at the far end of the stroke; `color` again for a flat one.
        color_to: Color,
        /// Whether to join the last point back to the first.
        closed: bool,
        /// How it is dashed, and whether it curves.
        pen: drawn::Pen,
    },
    /// A filled shape through listed points.
    Polygon {
        /// The shape, and what is done at each of its corners.
        outline: outline::Outline,
        /// Fill colour.
        color: Color,
        /// A line drawn round it.
        rim: drawn::Rim,
    },
    /// A series plotted across the node, optionally filled beneath.
    Chart {
        /// The series, each 0.0 on the bottom edge to 1.0 on the top.
        values: Vec<f32>,
        /// Thickness of the line along the top of the series.
        width: u32,
        /// Colour of that line. Transparent leaves only the fill.
        stroke: Color,
        /// Colour of the area beneath it. Transparent leaves only the line.
        fill: Color,
        /// How many samples to keep, or 0 to hold whatever the scene listed.
        ///
        /// Past zero the chart is a rolling window: a reading pushes a sample
        /// onto the end and the oldest one falls off.
        history: u32,
        /// Samples at or past this fraction take the caution colours. Above
        /// 1.0 there is no caution band at all.
        warn: f32,
        /// The line's colour there.
        warn_stroke: Color,
        /// The area's colour there. The same as `fill` unless the scene says
        /// otherwise, so that a band changes the line and not the area.
        warn_fill: Color,
        /// Samples at or past this fraction take the danger colours.
        danger: f32,
        /// The line's colour there.
        danger_stroke: Color,
        /// The area's colour there, treated as `warn_fill` is.
        danger_fill: Color,
        /// The colour the oldest sample fades towards, or `None` to hold one
        /// colour the whole way.
        ///
        /// A colour rather than an alpha because the surfaces this targets
        /// write colours instead of blending them.
        fade_to: Option<Color>,
        /// Which end the newest sample is at.
        newest: Newest,
        /// Milliseconds between samples, or 0 to take one per reading.
        ///
        /// Past zero the newest point follows the gauge live and
        /// [`crate::anim::tick_charts`] steps the trace this often, so the
        /// window covers `history * period_ms` however fast readings arrive.
        period_ms: u32,
        /// Microseconds accumulated towards the next sample.
        elapsed_us: u64,
    },
    /// A number in seven-segment cells.
    SevenSeg {
        /// The characters to show. Digits, a minus and a space are the ones
        /// with a shape; anything else is blank.
        text: String,
        /// A segment that is lit.
        color: Color,
        /// A segment that is not. Transparent draws nothing.
        ghost: Color,
        /// Segment thickness in pixels.
        thickness: u32,
        /// How many cells the readout has, whatever the text is. 0 sizes the
        /// field to the text.
        digits: u32,
        /// How the digits are cut, and what stands behind them.
        style: readout::SegStyle,
    },
    /// A fill that ramps from one colour to another across the widget.
    Gradient {
        /// The colour at the top, or at the left.
        from: Color,
        /// The colour at the bottom, or at the right.
        to: Color,
        /// Whether the ramp runs down rather than across.
        vertical: bool,
    },
    /// Tick marks along an edge, with numbers and a spine if asked. Boxed,
    /// as the rarer parts of a bank and a lamp are, so that every node does
    /// not carry the room for them.
    Ruler(alloc::boxed::Box<ruler::Ruler>),
    /// A bargraph of discrete cells.
    ///
    /// Colour bands are determined by cell position, not the reading.
    SegBar {
        /// How far the reading has got, 0.0 to 1.0.
        value: f32,
        /// How many cells.
        segments: u32,
        /// Pixels of dark between cells. Never against the outside of the box.
        gap: u32,
        /// A lit cell outside every band.
        fill: Color,
        /// The colour a lit cell takes at the top of the scale, ramping from
        /// `fill`; the same as `fill` for a flat bar. Bands still apply over
        /// the ramp.
        fill_to: Color,
        /// A cell that is not lit. Transparent leaves it unpainted.
        track: Color,
        /// How much of its cell an unlit one paints.
        track_shape: TrackShape,
        /// Bands up the scale, each colouring the cells from where it starts.
        /// Empty leaves the bank one colour.
        zones: Vec<Zone>,
        /// The colour of the cell the reading is standing on, or `None` for
        /// an evenly lit bar. It overrides all but a band.
        cursor: Option<Color>,
        /// How many cells the mark covers, counting back from the reading.
        /// 0 and 1 both mean the single cell the reading stands on.
        cursor_size: u32,
        /// Which cells the reading lights.
        lights: Lights,
        /// Whether cells stack upwards rather than running rightwards.
        vertical: bool,
        /// How far across each cell reaches, 0.0 to 1.0, cut from the base
        /// edge. Empty for a plain bargraph whose cells fill their box.
        profile: Vec<f32>,
        /// How far up its envelope each lit cell reaches, 0.0 to 1.0.
        ///
        /// The second axis: `value` decides how many cells light, and this
        /// how tall the lit ones stand within the shape `profile` cuts.
        height: f32,
        /// How many pieces each cell is cut into across its width, or 0 to
        /// leave the cells solid.
        ///
        /// A piece is lit or unlit, never part of each, and the pieces are
        /// measured across the whole widget so they line up along the bank.
        divisions: u32,
        /// Pixels of dark between those pieces.
        div_gap: u32,
        /// A second colour on every Nth cell, under only the marker.
        accent: Option<Accent>,
        /// Curves the bank's two long sides are cut to, in place of the box's
        /// own edges.
        edges: alloc::boxed::Box<bank::Edges>,
        /// Dashes cut to a pattern of each cell's own, and the least a lit
        /// cell stands.
        columns: alloc::boxed::Box<bank::Columns>,
    },
    /// A ruled grid, like the one etched across a panel's glass.
    Grid {
        /// Spacing of the vertical lines. 0 leaves that axis unruled.
        pitch_x: u32,
        /// Spacing of the horizontal lines. 0 leaves that axis unruled.
        pitch_y: u32,
        /// Equal spaces across to rule the box into, in place of `pitch_x`.
        columns: u32,
        /// Equal spaces down to rule it into, in place of `pitch_y`.
        rows: u32,
        /// Line thickness.
        width: u32,
        /// Line colour.
        color: Color,
        /// The lines among them that are heavier.
        major: drawn::Major,
    },
    /// A telltale lamp: on, off, or somewhere between.
    ///
    /// Not a [`Kind::Bar`] at full value, because a lamp is not a
    /// measurement: it has a lit colour, an unlit one and a brightness.
    Led {
        /// The lit colour.
        color: Color,
        /// Brightness, 0.0 dark to 1.0 full. Values between dim the colour.
        level: f32,
        /// How visible an unlit lamp is, 0.0 invisible to 1.0 fully lit: the
        /// shorthand the builder computes [`off`](Self::Led::off) from when
        /// a scene does not name one.
        glow: f32,
        /// The unlit colour, which `level` lights from towards `color`.
        ///
        /// Its own colour rather than a dimmed `color`, because a real lamp
        /// behind an amber lens is grey when dark, not dim amber.
        off: Color,
        /// The symbol the lamp carries, or `None` for a plain rectangle.
        symbol: Option<symbol::Symbol>,
        /// The colour of a symbol printed over a lamp that lights whole; `None` lights the symbol.
        mask: Option<Color>,
        /// Its legend, its border and its own shape, and how its symbol is drawn.
        print: alloc::boxed::Box<symbol::Print>,
    },
    /// A rectangle with rounded corners, or an outline with them.
    ///
    /// Separate from [`Kind::Panel`] so the common square case keeps one span a row.
    RoundRect {
        /// Fill colour.
        background: Color,
        /// The box or an outline in its place, and its corners.
        outline: outline::Outline,
    },
    /// A ring shaded like turned metal, inscribed in the node.
    Bezel(mech::Bezel),
    /// A round face set back behind its rim, inscribed in the node.
    Dial(mech::Dial),
    /// A counter of numbered wheels, as a mechanical odometer has.
    Odometer(mech::Drum),
    /// A brushed metal surface, filling the node or an outline within it.
    Metal(mech::Metal),
    /// A shiny surface throwing back the widgets beside it.
    Reflection(alloc::boxed::Box<reflection::Reflection>),
    /// A bargraph whose cells follow a path.
    Sweep(sweep::Sweep),
    /// A horizontal or vertical bar filled to some fraction, the primitive
    /// every gauge in a cluster is built from.
    Bar {
        /// Filled portion, clamped to 0.0..=1.0 when drawn.
        value: f32,
        /// Colour of the filled part.
        fill: Color,
        /// Colour of the unfilled remainder.
        track: Color,
        /// Bands up the scale, each colouring the fill from where it starts.
        /// Empty leaves the bar one colour.
        zones: Vec<Zone>,
        /// Whether the bar grows upwards rather than rightwards.
        vertical: bool,
    },
}

#[cfg(test)]
mod tests;
