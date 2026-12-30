// SPDX-License-Identifier: GPL-3.0-only
//! What a widget's properties are, and what they currently hold.
//!
//! One table rather than a match arm per property in the panel code, so a
//! field the parser learns is added in one place. Descriptions and current
//! values come back together, leaving no second match to drift out of step.

use copilot::Color;
use copilot::widget::{Align, Kind, NeedleShape, VAlign};

mod bank;
/// Consistent, validated controls shared by the property editors.
pub(crate) mod controls;
mod drawn;
pub(crate) mod lamp;
mod mech;
pub(crate) mod palette;
/// Human-readable field labels without changing the scene vocabulary.
pub(crate) mod presentation;
mod readout;
mod rule;
mod shine;
mod sum;

/// One editable property, named as the scene format names it.
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// An RGBA colour.
    Color(Color),
    /// A run of text.
    Text(String),
    /// A 0.0..=1.0 fraction.
    Frac(f32),
    /// A fraction that may sit outside 0.0..=1.0, such as a band threshold
    /// parked above the top of a scale to switch the band off.
    Ratio(f32),
    /// A count or a pixel measurement.
    Count(u32),
    /// A whole number that may be negative, such as an angle.
    Whole(i32),
    /// A yes or no.
    Flag(bool),
    /// One of a fixed set of words.
    Choice(&'static str, &'static [&'static str]),
    /// Lists of lengths typed on one line, such as a bank's dash patterns.
    Lengths(String),
}

impl Value {
    /// The property as it should be written into the scene file. A colour
    /// always carries its alpha, so it is spelled the same way everywhere.
    #[must_use]
    pub fn to_scene(&self) -> String {
        match self {
            Value::Color(c) => format!("\"#{:02x}{:02x}{:02x}{:02x}\"", c.r, c.g, c.b, c.a),
            Value::Text(t) => {
                let mut out = String::with_capacity(t.len() + 2);
                out.push('"');
                for ch in t.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\t' => out.push_str("\\t"),
                        // A control character would end the document at the
                        // lexer rather than at the field that holds it.
                        c if (c as u32) < 0x20 => {
                            out.push_str(&format!("\\u{:04x}", c as u32));
                        }
                        c => out.push(c),
                    }
                }
                out.push('"');
                out
            }
            Value::Frac(f) | Value::Ratio(f) => f.to_string(),
            Value::Count(n) => n.to_string(),
            Value::Whole(n) => n.to_string(),
            Value::Flag(b) => b.to_string(),
            Value::Choice(word, _) => format!("\"{word}\""),
            Value::Lengths(typed) => bank::to_scene(typed),
        }
    }
}

/// The words a label's alignment may take, in the scene format's spelling.
const ALIGNMENTS: &[&str] = &["left", "center", "right"];

/// The words a label's vertical alignment may take.
const VALIGNMENTS: &[&str] = &["top", "middle", "bottom"];

/// The words a pager's axis may take.
const AXES: &[&str] = &["horizontal", "vertical"];

/// How much of its cell an unlit `segbar` cell paints.
const TRACK_SHAPES: &[&str] = &["lit", "envelope", "box"];

/// Which cells of a `segbar` the reading lights.
const LIGHTS: &[&str] = &["bar", "all", "one"];

/// What a needle may be drawn as.
const NEEDLE_SHAPES: &[&str] = &["bar", "taper", "points", "image"];

/// Which end of a `chart` the newest sample is at.
const NEWEST: &[&str] = &["right", "left"];

fn valign_word(a: VAlign) -> &'static str {
    match a {
        VAlign::Top => "top",
        VAlign::Middle => "middle",
        VAlign::Bottom => "bottom",
    }
}

fn align_word(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
    }
}

/// Every editable property of `kind`, with what it holds now.
///
/// `rect` and `name` are absent: they belong to every widget alike and the
/// panel gives them their own rows.
#[must_use]
pub fn fields(kind: &Kind) -> Vec<(&'static str, Value)> {
    if let Some(fields) = mech::fields(kind)
        .or_else(|| lamp::fields(kind))
        .or_else(|| rule::fields(kind))
        .or_else(|| drawn::fields(kind))
        .or_else(|| shine::fields(kind))
        .or_else(|| readout::fields(kind))
    {
        return fields;
    }
    match kind {
        // A radius on a panel is offered at nought: setting one is what
        // makes it a rounded one.
        Kind::Panel { background } => vec![
            ("background", Value::Color(*background)),
            ("radius", Value::Count(0)),
        ],
        Kind::Pager {
            page,
            axis,
            wrap,
            swipe,
            slide,
        } => vec![
            ("page", Value::Count(*page)),
            ("axis", Value::Choice(axis.name(), AXES)),
            ("wrap", Value::Flag(*wrap)),
            ("swipe", Value::Flag(*swipe)),
            ("slide", Value::Count(*slide)),
        ],
        Kind::Menu {
            menu,
            color,
            selected,
            editing,
            scale,
            row,
            steppers,
        } => vec![
            ("menu", Value::Text(menu.clone())),
            ("color", Value::Color(*color)),
            ("selected", Value::Color(*selected)),
            ("editing", Value::Color(*editing)),
            ("scale", Value::Count(u32::from(*scale))),
            ("row", Value::Count(*row)),
            ("steppers", Value::Flag(*steppers)),
        ],
        Kind::Fps {
            text,
            color,
            scale,
            align,
            valign,
            suffix,
        } => vec![
            ("text", Value::Text(text.clone())),
            ("suffix", Value::Text(suffix.clone())),
            ("color", Value::Color(*color)),
            ("scale", Value::Count(u32::from(*scale))),
            ("align", Value::Choice(align_word(*align), ALIGNMENTS)),
            ("valign", Value::Choice(valign_word(*valign), VALIGNMENTS)),
        ],
        Kind::Frame {
            color,
            width,
            radius,
        } => vec![
            ("color", Value::Color(*color)),
            ("width", Value::Count(*width)),
            ("radius", Value::Count(*radius)),
        ],
        Kind::Label {
            text,
            color,
            scale,
            align,
            valign,
            // Chosen from a list that depends on the scene's own fonts, so
            // the pane gives it a row of its own.
            font: _,
        } => vec![
            ("text", Value::Text(text.clone())),
            ("color", Value::Color(*color)),
            ("scale", Value::Count(u32::from(*scale))),
            ("align", Value::Choice(align_word(*align), ALIGNMENTS)),
            ("valign", Value::Choice(valign_word(*valign), VALIGNMENTS)),
        ],
        Kind::Image { image } => vec![("image", Value::Count(*image))],
        Kind::Anim {
            anim,
            frame,
            playing,
            speed,
            ..
        } => vec![
            ("anim", Value::Count(*anim)),
            ("frame", Value::Count(*frame)),
            ("playing", Value::Flag(*playing)),
            // Speed is not a fraction: half is 0.5 and double is 2.0, and
            // clamping it to one would take away the faster half.
            ("speed", Value::Ratio(*speed)),
        ],
        Kind::Bar {
            value,
            fill,
            track,
            vertical,
            ..
        } => vec![
            ("value", Value::Frac(*value)),
            ("fill", Value::Color(*fill)),
            ("track", Value::Color(*track)),
            ("vertical", Value::Flag(*vertical)),
        ],
        Kind::Arc {
            start,
            end,
            value,
            thickness,
            fill,
            track,
            segments,
            gap,
            cursor,
            cursor_size,
            lights,
            ..
        } => vec![
            ("start", Value::Whole(*start)),
            ("end", Value::Whole(*end)),
            ("value", Value::Frac(*value)),
            ("thickness", Value::Count(*thickness)),
            ("fill", Value::Color(*fill)),
            ("track", Value::Color(*track)),
            ("segments", Value::Count(*segments)),
            ("gap", Value::Count(*gap)),
            ("cursor", Value::Color(cursor.unwrap_or(*fill))),
            ("cursor_size", Value::Count(*cursor_size)),
            ("lights", Value::Choice(lights.name(), LIGHTS)),
        ],
        Kind::Needle {
            start,
            end,
            value,
            width,
            color,
            hub,
            shape,
            tip,
            tail,
            inset,
            length,
            image,
            hub_color,
            cap,
            cap_color,
            // An outline and a pivot are pairs of numbers, which are written
            // in the scene source rather than typed into a box.
            points: _,
            pivot: _,
        } => {
            let mut fields = vec![
                ("start", Value::Whole(*start)),
                ("end", Value::Whole(*end)),
                ("value", Value::Frac(*value)),
                ("shape", Value::Choice(shape.name(), NEEDLE_SHAPES)),
                ("width", Value::Count(*width)),
                ("color", Value::Color(*color)),
                ("length", Value::Count(*length)),
                ("tail", Value::Count(*tail)),
                ("inset", Value::Count(*inset)),
            ];
            // Only the fields the chosen shape reads, so a box is never
            // offered that changes nothing on the canvas.
            match shape {
                NeedleShape::Taper => fields.push(("tip", Value::Count(*tip))),
                NeedleShape::Image => fields.push(("image", Value::Count(*image))),
                NeedleShape::Bar | NeedleShape::Points => {}
            }
            fields.extend([
                ("hub", Value::Count(*hub)),
                ("hub_color", Value::Color(*hub_color)),
                ("cap", Value::Count(*cap)),
                ("cap_color", Value::Color(*cap_color)),
            ]);
            fields
        }
        Kind::Scale {
            start,
            end,
            ticks,
            major_every,
            length,
            width,
            color,
            major_color,
            label_scale,
            label_from,
            label_to,
            label_inset,
            label_color,
            label_decimals,
        } => vec![
            ("start", Value::Whole(*start)),
            ("end", Value::Whole(*end)),
            ("ticks", Value::Count(*ticks)),
            ("major_every", Value::Count(*major_every)),
            ("length", Value::Count(*length)),
            ("width", Value::Count(*width)),
            ("color", Value::Color(*color)),
            ("major_color", Value::Color(*major_color)),
            ("label_scale", Value::Count(u32::from(*label_scale))),
            ("label_from", Value::Ratio(*label_from)),
            ("label_to", Value::Ratio(*label_to)),
            ("label_decimals", Value::Count(u32::from(*label_decimals))),
            ("label_inset", Value::Count(*label_inset)),
            ("label_color", Value::Color(*label_color)),
        ],
        Kind::Gradient { from, to, vertical } => vec![
            ("from", Value::Color(*from)),
            ("to", Value::Color(*to)),
            ("vertical", Value::Flag(*vertical)),
        ],
        Kind::SegBar {
            value,
            segments,
            gap,
            fill,
            fill_to,
            track,
            track_shape,
            cursor,
            cursor_size,
            lights,
            vertical,
            height,
            divisions,
            div_gap,
            accent,
            columns,
            ..
        } => {
            let mut fields = vec![
                ("value", Value::Frac(*value)),
                ("segments", Value::Count(*segments)),
                ("gap", Value::Count(*gap)),
                ("group", Value::Count(columns.group)),
                ("group_gap", Value::Count(columns.group_gap)),
                ("fill", Value::Color(*fill)),
                ("fill_to", Value::Color(*fill_to)),
                (
                    "track_shape",
                    Value::Choice(track_shape.name(), TRACK_SHAPES),
                ),
                ("track", Value::Color(*track)),
                // The marker's colour, shown as the body's until one is set: the
                // row is where an author goes to add one, so it has to be there
                // before there is anything to show.
                ("cursor", Value::Color(cursor.unwrap_or(*fill))),
                ("cursor_size", Value::Count(*cursor_size)),
                ("lights", Value::Choice(lights.name(), LIGHTS)),
                ("vertical", Value::Flag(*vertical)),
                // The second axis: how far up its envelope each lit cell stands.
                ("height", Value::Frac(*height)),
                ("height_min", Value::Count(columns.height_min)),
                ("divisions", Value::Count(*divisions)),
                ("dashes", Value::Lengths(bank::text(columns))),
                ("div_gap", Value::Count(*div_gap)),
                // `profile` is absent for the reason `points` is: a curve is
                // shaped on the preview instead -- see `crate::curve`.
            ];
            fields.extend(lamp::accent_fields(*accent, *fill, *track));
            fields
        }
        Kind::RoundRect {
            background,
            outline,
        } => vec![
            ("background", Value::Color(*background)),
            ("radius", Value::Count(outline.radius)),
        ],
        Kind::Chart {
            width,
            stroke,
            fill,
            history,
            warn,
            warn_stroke,
            warn_fill,
            danger,
            danger_stroke,
            danger_fill,
            fade_to,
            newest,
            period_ms,
            ..
        } => vec![
            // `values` is absent for the reason a line's `points` are. A
            // tracking chart writes its own.
            ("width", Value::Count(*width)),
            ("stroke", Value::Color(*stroke)),
            ("fill", Value::Color(*fill)),
            ("history", Value::Count(*history)),
            ("period_ms", Value::Count(*period_ms)),
            ("warn", Value::Ratio(*warn)),
            ("warn_stroke", Value::Color(*warn_stroke)),
            ("warn_fill", Value::Color(*warn_fill)),
            ("danger", Value::Ratio(*danger)),
            ("danger_stroke", Value::Color(*danger_stroke)),
            ("danger_fill", Value::Color(*danger_fill)),
            ("fade_to", Value::Color(fade_to.unwrap_or(*stroke))),
            ("newest", Value::Choice(newest.name(), NEWEST)),
        ],
        // `Kind` is `#[non_exhaustive]`, so a newer copilot can carry a widget
        // this editor has never heard of. Showing no properties beats refusing
        // to build against a library that grew.
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
