// SPDX-License-Identifier: GPL-3.0-only
//! Reading a rig's `menus` entries.
//!
//! An optional field of the wrong type is refused rather than read as absent,
//! because an item's kind is inferred from which fields it has.

use alloc::string::ToString;
use alloc::vec::Vec;

use super::{RigError, present};
use crate::menu::{Item, ItemKind, Menu};
use crate::scene::Value;

/// Read one `menus` entry.
pub(super) fn menu(val: &Value) -> Result<Menu, RigError> {
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .ok_or(RigError::Missing { field: "menu name" })?;
    let bad = |field: &'static str| RigError::BadMenu {
        menu: name.to_string(),
        field,
    };
    // The heading defaults to the lookup name, so a one-menu rig need not say
    // the same word twice.
    let title = match present(val, "title") {
        Some(v) => v.as_str().ok_or_else(|| bad("title"))?,
        None => name,
    };

    // A menu the spec describes rather than one the file lists. The rows come
    // from `cogware_can::config`, so the day the bus spec grows a setting
    // every rig that says this grows a row for it and no file is edited.
    if let Some(from) = val.get("from") {
        let from = from.as_str().ok_or_else(|| bad("from"))?;
        if from != crate::menu::config::SOURCE {
            return Err(RigError::UnknownMenuSource(from.to_string()));
        }
        // Listing items as well is a file contradicting itself about where
        // the menu comes from, and quietly appending them would make the
        // order depend on which half was written first.
        if val.get("items").is_some() {
            return Err(bad("items"));
        }
        return Ok(Menu::from_config(name, title));
    }

    let mut out = Menu::new(name, title);
    let items = val
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("items"))?;
    for entry in items {
        out.push(item(entry, name)?);
    }
    Ok(out)
}

/// Read one entry of a menu's `items`. The kind is inferred from the fields
/// present: `setting` takes a row from the bus spec, `options` makes a
/// choice, `max` a number, none of them an action.
fn item(val: &Value, menu: &str) -> Result<Item, RigError> {
    let bad = |field: &'static str| RigError::BadMenu {
        menu: menu.to_string(),
        field,
    };
    let number = |field: &'static str| match present(val, field) {
        Some(v) => v.as_f64().map(Some).ok_or_else(|| bad(field)),
        None => Ok(None),
    };
    // One row of the bus spec among a menu's own: the setting's range and
    // current value, under this menu's label and step. Named by its key,
    // which is how `Menu::apply_config` finds its way back.
    if let Some(key) = present(val, "setting") {
        let setting = key
            .as_str()
            .and_then(cogware_can::config::by_key)
            .ok_or_else(|| bad("setting"))?;
        let mut item = crate::menu::config::item_for(setting);
        if let Some(label) = present(val, "label") {
            item.label = label.as_str().ok_or_else(|| bad("label"))?.to_string();
        }
        if let (Some(by), ItemKind::Number { step, .. }) = (number("step")?, &mut item.kind) {
            if by <= 0.0 {
                return Err(bad("step"));
            }
            *step = by as f32;
        }
        return Ok(item);
    }
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("item name"))?;
    let label = match present(val, "label") {
        Some(v) => v.as_str().ok_or_else(|| bad("label"))?,
        None => name,
    };

    if let Some(options) = val.get("options") {
        let options = options.as_array().ok_or_else(|| bad("options"))?;
        let mut list = Vec::with_capacity(options.len());
        for o in options {
            list.push(o.as_str().ok_or_else(|| bad("options"))?.to_string());
        }
        if list.is_empty() {
            return Err(bad("options"));
        }
        let index = match present(val, "value") {
            Some(v) => v
                .as_i64()
                .and_then(|i| u32::try_from(i).ok())
                .ok_or_else(|| bad("value"))?,
            None => 0,
        };
        return Ok(Item::choice(name, label, index, list));
    }

    // All four are read before the kind is settled, so a mistyped one is
    // reported rather than turning a number into an action.
    let (min, max, step, value) = (
        number("min")?,
        number("max")?,
        number("step")?,
        number("value")?,
    );
    let Some(max) = max else {
        return Ok(Item::action(name, label));
    };
    let min = min.unwrap_or(0.0);
    let mut item = Item::number(
        name,
        label,
        value.unwrap_or(min) as f32,
        min as f32,
        max as f32,
        step.unwrap_or(1.0) as f32,
    );
    if let Some(unit) = present(val, "unit") {
        item.unit = unit.as_str().ok_or_else(|| bad("unit"))?.to_string();
    }
    Ok(item)
}
