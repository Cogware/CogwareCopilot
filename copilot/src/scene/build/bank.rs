// SPDX-License-Identifier: GPL-3.0-only
//! Reading what a `segbar`'s columns have of their own.

use alloc::vec::Vec;

use crate::widget::bank::{Columns, MAX_DASHES, MAX_PATTERNS};

use super::super::value::Value;
use super::BuildError;
use super::fields::{count, pixels};

/// Read a bank's `dashes`, `height_min`, `group` and `group_gap`.
///
/// `dashes` is one list of dash lengths for every cell, or a list of such
/// lists, one a cell, repeating along the bank.
pub(super) fn columns(val: &Value) -> Result<Columns, BuildError> {
    let field = "dashes";
    let bad = BuildError::BadField { field };
    let pattern = |list: &[Value]| {
        if list.is_empty() || list.len() > MAX_DASHES {
            return Err(bad.clone());
        }
        list.iter()
            .map(|n| {
                n.as_f64()
                    .filter(|l| l.is_finite() && *l > 0.0)
                    .map(|l| l as f32)
                    .ok_or(bad.clone())
            })
            .collect::<Result<Vec<f32>, _>>()
    };
    let patterns = match val.get(field) {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => match v.as_array().ok_or(bad.clone())? {
            [] => Vec::new(),
            list if list[0].as_array().is_some() => {
                if list.len() > MAX_PATTERNS {
                    return Err(bad);
                }
                list.iter()
                    .map(|p| pattern(p.as_array().ok_or(bad.clone())?))
                    .collect::<Result<_, _>>()?
            }
            list => alloc::vec![pattern(list)?],
        },
    };
    let mut columns = Columns::new(&patterns, pixels(val, "height_min", 0, 0)?);
    columns.group = count(val, "group", 0)?;
    // Wide enough to be seen as a break without being told how wide.
    let wide = pixels(val, "gap", 0, 2)?.saturating_mul(3);
    columns.group_gap = pixels(val, "group_gap", 0, wide)?;
    Ok(columns)
}
