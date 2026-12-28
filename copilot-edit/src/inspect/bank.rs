// SPDX-License-Identifier: GPL-3.0-only
//! A bank's dash patterns as a line of text an author can type.
//!
//! `12 9 14 / 10 10 8` is two patterns, the first for the first cell. The
//! scene holds them as lists of numbers.

use copilot::widget::bank::{Columns, MAX_DASHES};

/// The patterns of `columns` as text: each dash as a share of its cell out
/// of 100, patterns separated by a stroke.
pub(super) fn text(columns: &Columns) -> String {
    let mut lengths = [0.0; MAX_DASHES];
    (0..columns.count())
        .map(|p| {
            let n = columns.lengths(p, &mut lengths);
            let shares: Vec<String> = lengths[..n]
                .iter()
                .map(|l| ((l * 1000.0).round() / 10.0).to_string())
                .collect();
            shares.join(" ")
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// What typed patterns are in a scene file. Anything that is not a length
/// is left out, so a line half typed still loads.
pub(super) fn to_scene(text: &str) -> String {
    let patterns: Vec<String> = text
        .split('/')
        .map(|pattern| {
            pattern
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter_map(|word| word.parse::<f32>().ok())
                .filter(|l| l.is_finite() && *l > 0.0)
                .take(MAX_DASHES)
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|pattern| !pattern.is_empty())
        .map(|pattern| format!("[{pattern}]"))
        .collect();
    format!("[{}]", patterns.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_patterns_become_lists_and_come_back_as_shares() {
        assert_eq!(to_scene("3 1 / 2, 2 x -4"), "[[3, 1], [2, 2]]");
        assert_eq!(to_scene("  "), "[]");
        assert_eq!(to_scene("/ 5 /"), "[[5]]");
        let columns = Columns::new(&[vec![3.0, 1.0], vec![2.0, 2.0]], 0);
        assert_eq!(text(&columns), "75 25 / 50 50");
        assert_eq!(text(&Columns::default()), "");
    }

    #[test]
    fn what_the_row_writes_is_a_scene_that_builds() {
        let source = format!(
            r#"{{"width":40,"height":40,"root":{{"type":"segbar","rect":[0,0,40,40],"dashes":{}}}}}"#,
            to_scene("12 9 14 / 10 10 8")
        );
        assert!(copilot::scene::build(&copilot::scene::parse(&source).unwrap()).is_ok());
    }
}
