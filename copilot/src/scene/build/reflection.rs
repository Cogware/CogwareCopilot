// SPDX-License-Identifier: GPL-3.0-only
//! Reading a `reflection`, and finding the widget it is of.

use alloc::boxed::Box;

use crate::widget::reflection::{Reflection, Side, Style};
use crate::widget::{Kind, NodeId};

use super::super::value::Value;
use super::fields::{MAX_EXTENT, colour, fraction, int, keyword, pixels, string};
use super::{BuildError, Scene};

/// Read an `offset_x` or `offset_y`, refusing one longer than any widget.
fn moved(val: &Value, field: &'static str) -> Result<i32, BuildError> {
    let n = int(val, field, 0)?;
    if i64::from(n).abs() > MAX_EXTENT {
        return Err(BuildError::BadField { field });
    }
    Ok(n)
}

pub(super) fn reflection(val: &Value) -> Result<Reflection, BuildError> {
    let style = keyword(val, "style", Style::parse, Style::Mirror)?;
    // A shelf falls away from the eye and a pane of glass does not.
    let fade = match style {
        Style::Mirror => 1.0,
        Style::Double => 0.0,
    };
    let named = !matches!(val.get("of"), None | Some(Value::Null));
    Ok(Reflection {
        style,
        side: keyword(val, "side", Side::parse, Side::Above)?,
        offset: (moved(val, "offset_x")?, moved(val, "offset_y")?),
        strength: fraction(val, "strength", 0.35)?,
        fade: fraction(val, "fade", fade)?,
        blur: pixels(val, "blur", 0, 0)?.min(crate::widget::reflection::MAX_BLUR),
        tint: colour(val, "tint", "#ffffffff")?,
        of: if named {
            Some(string(val, "of")?)
        } else {
            None
        },
        source: None,
    })
}

/// Give every reflection of one widget that widget. A name the scene does
/// not have stops it building, as a ruler's does.
pub(super) fn settle(scene: &mut Scene) -> Result<(), BuildError> {
    let bad = BuildError::BadField { field: "of" };
    for id in (0..scene.tree.len() as u32).map(NodeId) {
        let Some(Kind::Reflection(look)) = scene.tree.get(id).map(|n| &n.kind) else {
            continue;
        };
        let Some(name) = look.of.as_deref().filter(|n| !n.is_empty()) else {
            continue;
        };
        let source = scene.tree.find(name).ok_or(bad.clone())?;
        if source == id {
            return Err(bad);
        }
        let look = Reflection {
            source: Some(source),
            ..(**look).clone()
        };
        scene.tree.set_kind(id, Kind::Reflection(Box::new(look)));
    }
    Ok(())
}
