// SPDX-License-Identifier: GPL-3.0-only
//! Reading the plain fields of a `bind` block.

use alloc::vec::Vec;

use crate::scene::build::BuildError;
use crate::scene::value::Value;

/// Read a binding's `stops`: `[shown value, fraction]` pairs. Absent is a
/// straight scale. The values must climb and the fractions must not fall,
/// because a scale that doubles back shows two readings as one.
pub(in crate::scene) fn stops(spec: &Value) -> Result<Vec<(f32, f32)>, BuildError> {
    let bad = BuildError::BadField { field: "stops" };
    let Some(list) = spec.get("stops").filter(|v| !matches!(v, Value::Null)) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<(f32, f32)> = Vec::new();
    for pair in list.as_array().ok_or(bad.clone())? {
        let Some([value, fraction]) = pair.as_array() else {
            return Err(bad);
        };
        let (Some(value), Some(fraction)) = (value.as_f64(), fraction.as_f64()) else {
            return Err(bad);
        };
        let (value, fraction) = (value as f32, fraction as f32);
        if !value.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(bad);
        }
        if out
            .last()
            .is_some_and(|last| value <= last.0 || fraction < last.1)
        {
            return Err(bad);
        }
        out.push((value, fraction));
    }
    if out.len() < 2 {
        return Err(bad);
    }
    Ok(out)
}

/// Read an optional small count, such as a digit count, defaulting to zero.
pub(super) fn small(val: &Value, field: &'static str) -> Result<u8, BuildError> {
    match val.get(field) {
        None | Some(Value::Null) => Ok(0),
        Some(v) => {
            let n = v.as_i64().ok_or(BuildError::BadField { field })?;
            u8::try_from(n).map_err(|_| BuildError::BadField { field })
        }
    }
}

/// Read an optional number, which may be written as an integer.
pub(in crate::scene) fn number(
    val: &Value,
    field: &'static str,
) -> Result<Option<f32>, BuildError> {
    match val.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let f = v.as_f64().ok_or(BuildError::BadField { field })? as f32;
            if f.is_nan() {
                return Err(BuildError::BadField { field });
            }
            Ok(Some(f))
        }
    }
}
