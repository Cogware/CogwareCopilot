// SPDX-License-Identifier: GPL-3.0-only
//! Sums typed into a number box: `738+154`, `2400/2`, `(900-60)/2`.
//!
//! Laying a panel out is arithmetic on its own numbers, and a box that only
//! takes the answer sends the person to a calculator for it.

/// What `text` comes to, or `None` when it is not a sum this understands.
pub(crate) fn value(text: &str) -> Option<f64> {
    let mut rest = text.trim();
    let v = sum(&mut rest, 0)?;
    (rest.is_empty() && v.is_finite()).then_some(v)
}

/// How deep brackets may nest, which is far past any sum typed by hand.
const DEPTH: u32 = 8;

fn sum(rest: &mut &str, depth: u32) -> Option<f64> {
    let mut total = product(rest, depth)?;
    loop {
        *rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('+') {
            *rest = after;
            total += product(rest, depth)?;
        } else if let Some(after) = rest.strip_prefix('-') {
            *rest = after;
            total -= product(rest, depth)?;
        } else {
            return Some(total);
        }
    }
}

fn product(rest: &mut &str, depth: u32) -> Option<f64> {
    let mut total = term(rest, depth)?;
    loop {
        *rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix(['*', 'x']) {
            *rest = after;
            total *= term(rest, depth)?;
        } else if let Some(after) = rest.strip_prefix('/') {
            *rest = after;
            total /= term(rest, depth)?;
        } else {
            return Some(total);
        }
    }
}

fn term(rest: &mut &str, depth: u32) -> Option<f64> {
    *rest = rest.trim_start();
    if let Some(after) = rest.strip_prefix('-') {
        *rest = after;
        return term(rest, depth).map(|v| -v);
    }
    if let Some(after) = rest.strip_prefix('(') {
        if depth >= DEPTH {
            return None;
        }
        *rest = after;
        let v = sum(rest, depth + 1)?;
        *rest = rest.trim_start().strip_prefix(')')?;
        return Some(v);
    }
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let v = rest[..end].parse::<f64>().ok()?;
    *rest = &rest[end..];
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn a_plain_number_is_itself_and_a_sum_is_worked_out() {
        assert_eq!(value("42"), Some(42.0));
        assert_eq!(value(" -3.5 "), Some(-3.5));
        assert_eq!(value("738+154"), Some(892.0));
        assert_eq!(value("2400/2 - 60"), Some(1140.0));
        assert_eq!(value("2+3*4"), Some(14.0));
        assert_eq!(value("(900-60)/2"), Some(420.0));
        assert_eq!(value("3x4"), Some(12.0));
    }

    #[test]
    fn anything_else_is_refused_rather_than_guessed_at() {
        for bad in [
            "",
            "abc",
            "1+",
            "(1+2",
            "1/0",
            "1 2",
            "((((((((((1))))))))))",
        ] {
            assert_eq!(value(bad), None, "{bad}");
        }
    }
}
