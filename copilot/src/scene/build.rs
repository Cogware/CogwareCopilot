// SPDX-License-Identifier: GPL-3.0-only
//! Turning a parsed document into a widget tree.
//!
//! This is the schema layer. [`crate::scene::parse()`] guarantees the text was
//! well-formed; everything here is about whether it described a scene that
//! makes sense, and every rejection names the field that caused it so an
//! error can point a scene author at the line they need to fix.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::Rect;
use crate::anim::{Animation, Animator, Easing, Property, Repeat};
use crate::asset::Scene;
use crate::widget::shadow::{self, Shadow};
use crate::widget::{Kind, NodeId, ROOT, Tree};

use super::bind::{self, Shape};
use super::touch;
use super::value::Value;

mod bank;
mod drawn;
mod fields;
mod lamp;
mod mech;
mod readout;
mod reflection;
mod ruler;
mod widget;

use fields::{flag, keyword, unsigned};

/// Why a scene document could not be turned into a tree.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildError {
    /// A required field was absent.
    Missing {
        /// Name of the absent field.
        field: &'static str,
    },
    /// A field had the wrong type or an unusable value.
    BadField {
        /// Name of the field that was unusable.
        field: &'static str,
    },
    /// "type" named a widget kind that does not exist.
    UnknownType,
    /// A colour string was not valid hex.
    BadColor {
        /// Name of the field that held the bad colour.
        field: &'static str,
    },
    /// The tree nested deeper than the builder allows.
    TooDeep,
    /// `bind.gauge` named a gauge the bus spec does not have.
    UnknownGauge(String),
    /// `bind.unit` named a unit the bus spec does not have.
    UnknownUnit(String),
    /// `bind.unit` is a real unit, but not of the gauge's dimension.
    WrongUnit {
        /// The gauge, by the spec's name for it.
        gauge: &'static str,
        /// The unit as the scene wrote it.
        unit: String,
    },
    /// `node` named an address the bus reserves: the gateway or broadcast.
    ReservedNode(u8),
    /// `touch.action` named something a widget cannot do.
    UnknownAction(String),
    /// `bind.indicator` named a tell-tale the bus spec does not have.
    UnknownIndicator(String),
    /// `font` named neither a compiled-in face nor a file in `fonts`.
    UnknownFont(String),
}

/// How deeply widgets may nest before the document is rejected.
pub const MAX_DEPTH: u32 = 64;

/// Build a widget tree, discarding everything else the scene asked for.
pub fn build(doc: &Value) -> Result<Tree, BuildError> {
    build_scene(doc).map(|s| s.tree)
}

/// Build a widget tree and collect the image paths it asked for.
///
/// The host must push one entry per request into an [`ImageTable`],
/// including a placeholder for any it could not load.
///
/// [`ImageTable`]: crate::asset::ImageTable
pub fn build_scene(doc: &Value) -> Result<Scene, BuildError> {
    let width = dimension(doc, "width")?;
    let height = dimension(doc, "height")?;
    let root = doc
        .get("root")
        .ok_or(BuildError::Missing { field: "root" })?;
    let requests = string_list(doc, "images")?;
    let anim_requests = string_list(doc, "anims")?;
    let font_requests = string_list(doc, "fonts")?;
    // What the document root draws with unless it says otherwise, and every
    // widget below inherits from there.
    let antialias = flag(doc, "antialias", false)?;
    // Optional: a bench scene has no bus to be a node on.
    let node = match doc.get("node") {
        None | Some(Value::Null) => None,
        Some(v) => Some(bind::node_address(v)?),
    };
    let shape = keyword(doc, "shape", Shape::parse, Shape::Rect)?;
    let light = fields::degrees(doc, "light_from", shadow::DEFAULT_LIGHT)?;

    let mut scene = Scene {
        tree: Tree::new(Rect::new(0, 0, width, height)),
        anims: Animator::new(),
        anim_requests,
        requests,
        font_requests,
        bindings: Vec::new(),
        rests: Vec::new(),
        hotspots: Vec::new(),
        node,
        shape,
    };
    scene.tree.set_light(light);
    insert(&mut scene, ROOT, root, 1, Some(antialias))?;
    ruler::follow(&mut scene)?;
    reflection::settle(&mut scene)?;
    touch::mark_current(&mut scene.tree, &scene.hotspots);
    scene.rests = bind::capture(&scene.tree, &scene.bindings);
    Ok(scene)
}

/// Read `width` or `height`: required, and at least one pixel.
fn dimension(doc: &Value, field: &'static str) -> Result<u32, BuildError> {
    let n = doc
        .get(field)
        .and_then(Value::as_i64)
        .ok_or(BuildError::Missing { field })?;
    if !(1..=fields::MAX_EXTENT).contains(&n) {
        return Err(BuildError::BadField { field });
    }
    Ok(n as u32)
}

/// Build one node, push it under `parent`, then recurse into its children.
fn insert(
    scene: &mut Scene,
    parent: NodeId,
    val: &Value,
    depth: u32,
    default_antialias: Option<bool>,
) -> Result<NodeId, BuildError> {
    if depth > MAX_DEPTH {
        return Err(BuildError::TooDeep);
    }

    let mut node = widget::node(val, default_antialias)?;
    // One light for the whole scene, so a rim and its face cannot disagree.
    match &mut node.kind {
        Kind::Bezel(look) => look.from = scene.tree.light(),
        Kind::Dial(look) => look.from = scene.tree.light(),
        // Here rather than with the label's other fields, because which
        // names exist depends on what the scene listed.
        Kind::Label { font, .. } | Kind::Odometer(crate::widget::mech::Drum { font, .. }) => {
            *font = named_font(val, &scene.font_requests)?.unwrap_or(*font);
        }
        Kind::Ruler(ruler) => {
            ruler.font = named_font(val, &scene.font_requests)?.unwrap_or(ruler.font);
        }
        Kind::Led { print, .. } => {
            print.font = named_font(val, &scene.font_requests)?.unwrap_or(print.font);
        }
        _ => {}
    }
    // `push` only fails on a parent that does not exist, and `parent` was
    // returned by a previous `push` or is ROOT.
    let id = scene.tree.push(parent, node).ok_or(BuildError::TooDeep)?;

    let cast = Shadow {
        distance: fields::pixels(val, "shadow", 0, 0)?.min(shadow::MAX_DISTANCE),
        color: fields::colour(val, "shadow_color", "#00000080")?,
    };
    scene.tree.set_shadow(id, Some(cast));
    let effects = shadow::Depth {
        glow: fields::pixels(val, "haze", 0, 0)?,
        glow_strength: (fields::fraction(val, "haze_strength", 0.6)? * 255.0) as u8,
        glow_only: fields::flag(val, "haze_only", false)?,
        soft: fields::pixels(val, "shadow_blur", 0, 0)?,
        sunk: fields::pixels(val, "sunk", 0, 0)?,
        sunk_color: fields::colour(val, "sunk_color", "#000000c0")?,
        glow_color: fields::optional_colour(val, "haze_color")?,
        glow_core: (fields::fraction(val, "haze_core", 0.0)? * 255.0) as u8,
        spill: fields::pixels(val, "spill", 0, 0)?,
        spill_strength: (fields::unbounded(val, "spill_strength", 0.3)?.clamp(0.0, 2.0) * 255.0)
            as u16,
        spill_color: fields::optional_colour(val, "spill_color")?,
    };
    let lit = effects.reach() > 0 || effects.soft > 0 || effects.sunk > 0;
    scene
        .tree
        .set_depth(id, if lit { effects } else { shadow::Depth::NONE });

    let hold = crate::widget::hold::Hold {
        clip: fields::flag(val, "clip", false)?,
        lean: fields::flag(val, "lean_contents", false)?,
    };
    scene.tree.set_hold(id, hold);
    // A reflection lies as the surface it is in does.
    let flat = scene
        .tree
        .get(id)
        .is_some_and(|n| matches!(n.kind, Kind::Reflection(_)));
    let turn = crate::widget::turn::Turn {
        degrees: if flat {
            0
        } else {
            fields::turn(val, "rotate")?
        },
        contents: fields::flag(val, "rotate_contents", false)?,
    };
    scene.tree.set_turn(id, turn);

    if let Some(spec) = val.get("animate") {
        scene.anims.push(animation(id, spec)?);
    }

    if let Some(spec) = val.get("bind") {
        // The node was pushed a moment ago, so the lookup cannot fail.
        let kind = &scene.tree.get(id).ok_or(BuildError::TooDeep)?.kind;
        bind::bindings(id, kind, spec, &mut scene.bindings)?;
    }

    // After the bindings, because print bound to light needs somewhere to
    // go when it is out whether or not the scene named a colour for it.
    let off = fields::optional_colour(val, "off")?;
    let bound = scene
        .bindings
        .iter()
        .any(|b| b.node == id && b.target == bind::BindTarget::Lit);
    let printed = scene.tree.get(id).is_some_and(|n| n.kind.ink().is_some());
    if printed && (off.is_some() || bound) {
        scene.tree.set_unlit(id, off, flag(val, "lit", true)?);
    }

    if let Some(spec) = val.get("touch") {
        scene.hotspots.push(touch::hotspot(id, spec)?);
    }

    match val.get("children") {
        None | Some(Value::Null) => {}
        Some(v) => {
            let kids = v
                .as_array()
                .ok_or(BuildError::BadField { field: "children" })?;
            for child in kids {
                insert(scene, id, child, depth + 1, None)?;
            }
        }
    }

    // After the children, because a pager cannot settle which of its pages is
    // showing until it has some. An authored page past the last one falls
    // back to the first rather than leaving the pager showing nothing: a
    // blank screen is indistinguishable from a crashed display.
    if let Some(page) = scene.tree.get(id).and_then(|n| n.kind.page())
        && scene.tree.set_page(id, page).is_none()
    {
        scene.tree.set_page(id, 0);
    }
    Ok(id)
}

/// The font a widget names with `font`, as [`crate::font::pick`] numbers
/// them, or `None` when it names none. Which names exist depends on what
/// the scene listed, so this is read once that is known.
fn named_font(val: &Value, listed: &[String]) -> Result<Option<u32>, BuildError> {
    let Some(v) = val.get("font").filter(|v| !matches!(v, Value::Null)) else {
        return Ok(None);
    };
    let name = v.as_str().ok_or(BuildError::BadField { field: "font" })?;
    crate::font::id_of(name, listed)
        .map(Some)
        .ok_or_else(|| BuildError::UnknownFont(name.to_string()))
}

/// Read an optional array of strings, such as an asset list.
fn string_list(doc: &Value, field: &'static str) -> Result<Vec<String>, BuildError> {
    match doc.get(field) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or(BuildError::BadField { field })?
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .map(ToString::to_string)
                    .ok_or(BuildError::BadField { field })
            })
            .collect(),
    }
}

/// Read an `animate` block, in which only `property`, `from` and `to` are
/// required.
fn animation(node: NodeId, spec: &Value) -> Result<Animation, BuildError> {
    let property = spec
        .get("property")
        .and_then(Value::as_str)
        .ok_or(BuildError::Missing { field: "property" })
        .and_then(|n| Property::parse(n).ok_or(BuildError::BadField { field: "property" }))?;
    let end = |field: &'static str| {
        spec.get(field)
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .ok_or(BuildError::Missing { field })
    };
    let from = end("from")?;
    let to = end("to")?;
    let duration_ms = unsigned(spec, "duration_ms", 1_000)?;

    let easing = keyword(spec, "easing", Easing::parse, Easing::default())?;
    let repeat = keyword(spec, "repeat", Repeat::parse, Repeat::default())?;

    Ok(Animation::new(
        node,
        property,
        from,
        to,
        duration_ms,
        easing,
        repeat,
    ))
}

#[cfg(test)]
mod tests;
