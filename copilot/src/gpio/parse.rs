// SPDX-License-Identifier: GPL-3.0-only
//! Reading a display's pins out of its rig entry.

use alloc::string::ToString;
use alloc::vec::Vec;

use super::{
    DEBOUNCE_US, Dir, Level, MAX_PINS, Pin, PinError, Pins, Pull, SWEEP_STEP_US, What, threshold,
};
use crate::scene::Value;
use crate::scene::bind::indicator_by_name;
use crate::scene::touch::{self, Action};

/// Read a display's `gpio` count and `pins` list.
pub(crate) fn pins(val: &Value) -> Result<Pins, PinError> {
    let count = match val.get("gpio") {
        None | Some(Value::Null) => 0,
        Some(v) => {
            let n = v.as_i64().ok_or(PinError::BadCount)?;
            u8::try_from(n)
                .ok()
                .filter(|n| *n <= MAX_PINS)
                .ok_or(PinError::BadCount)?
        }
    };

    let debounce_us = match val.get("debounce_us") {
        None | Some(Value::Null) => DEBOUNCE_US,
        Some(v) => v
            .as_i64()
            .and_then(|us| u64::try_from(us).ok())
            .ok_or(PinError::BadField {
                field: "debounce_us",
            })?,
    };

    let mut pins: Vec<Pin> = Vec::new();
    if let Some(list) = val.get("pins") {
        let entries = list.as_array().ok_or(PinError::BadList)?;
        for entry in entries {
            let p = pin(entry, count)?;
            if pins.iter().any(|x| x.pin == p.pin) {
                return Err(PinError::Duplicate(p.pin));
            }
            pins.push(p);
        }
    }

    let sweep = sweep(val, &pins)?;

    Ok(Pins {
        count,
        pins,
        debounce_us,
        sweep,
        sweep_step_us: SWEEP_STEP_US,
        settled: 0,
        pending: 0,
        since_us: 0,
        seen: false,
    })
}

/// Read the optional `boot_sweep` list against the mapped `pins`. The order
/// is the file's, not the pin numbering's, because it is a wave somebody
/// watches.
fn sweep(val: &Value, pins: &[Pin]) -> Result<Vec<u8>, PinError> {
    // The step is fixed at `SWEEP_STEP_US`: a key for it adds a short string
    // here that LLVM's Xtensa backend fails to select, which stops the ESP32
    // nodes building.
    let block = match val.get("boot_sweep") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(block) => block,
    };
    let mut order = Vec::new();
    for entry in block.as_array().ok_or(PinError::BadList)? {
        let n = entry.as_i64().unwrap_or(-1);
        // The sweep drives each pin it names, so one wired as an input, or
        // not wired at all, would be driven against whatever is on it.
        let pin = u8::try_from(n)
            .ok()
            .filter(|n| pins.iter().any(|p| p.pin == *n && p.dir == Dir::Out))
            .ok_or(PinError::BadPin(n))?;
        if order.contains(&pin) {
            return Err(PinError::Duplicate(pin));
        }
        order.push(pin);
    }
    Ok(order)
}

/// Read one `pins` entry against the display's pin count.
pub(super) fn pin(val: &Value, count: u8) -> Result<Pin, PinError> {
    let n = val.get("pin").and_then(Value::as_i64).unwrap_or(-1);
    let pin = u8::try_from(n)
        .ok()
        .filter(|p| *p >= 1 && *p <= count)
        .ok_or(PinError::BadPin(n))?;

    let word = |field: &'static str| -> Result<Option<&str>, PinError> {
        match val.get(field) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => Ok(Some(v.as_str().ok_or(PinError::BadField { field })?)),
        }
    };

    let dir = match word("dir")? {
        None => Dir::In,
        Some(s) => Dir::parse(s).ok_or(PinError::BadField { field: "dir" })?,
    };
    let active = match word("active")? {
        None => Level::High,
        Some(s) => Level::parse(s).ok_or(PinError::BadField { field: "active" })?,
    };
    let pull = match word("pull")? {
        None => Pull::None,
        Some(s) => Pull::parse(s).ok_or(PinError::BadField { field: "pull" })?,
    };
    let label = word("label")?.map(ToString::to_string);

    let what = if let Some(threshold) = threshold::parse(val, pin, dir)? {
        What::Threshold(threshold)
    } else {
        match (word("indicator")?, val.get("action")) {
            // Naming both is a file contradicting itself about what the wire does.
            (Some(_), Some(_)) | (None, None) => return Err(PinError::NotWired(pin)),
            (Some(name), None) => What::Lamp(
                indicator_by_name(name)
                    .ok_or_else(|| PinError::UnknownIndicator(name.to_string()))?,
            ),
            (None, Some(_)) => {
                if dir == Dir::Out {
                    return Err(PinError::OutputAction(pin));
                }
                let action = touch::action(val).map_err(PinError::BadAction)?;
                // A widget's `page` action may leave the pager out and mean the
                // nearest one enclosing it. A pin is not in the tree at all, so
                // there is nothing to look up from and the rig has to say.
                if matches!(&action, Action::Page { pager: None, .. }) {
                    return Err(PinError::NoPager(pin));
                }
                What::Press(action)
            }
        }
    };

    Ok(Pin {
        pin,
        label,
        dir,
        active,
        pull,
        what,
    })
}
