// SPDX-License-Identifier: GPL-3.0-only
//! Structural edits to a scene, performed on the text.
//!
//! Widgets are added, removed and replaced by splicing bytes, so comments,
//! blank lines, key order and the author's own indentation survive — which a
//! round trip through [`super::Value`] cannot promise. The delicate part is
//! commas: an element removed from the middle takes the comma after it, and
//! the last element takes the one before instead.

use alloc::string::String;
use alloc::vec::Vec;

use super::lex::{Lexer, Spanned, Token};
use super::locate::{Step, locate};
use super::value::Span;

const fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// The tokens of a document, and where one value sits among them.
///
/// Neighbours are found among tokens rather than bytes because the lexer has
/// already stepped over comments: a comma inside one is not a separator, and
/// text spliced in after one would be swallowed by it.
struct Around<'a> {
    tokens: Vec<Spanned<Token<'a>>>,
    /// Index of the value's first token.
    first: usize,
    /// Index of the value's last token.
    last: usize,
}

impl<'a> Around<'a> {
    fn new(src: &'a str, value: Span) -> Option<Self> {
        let mut lexer = Lexer::new(src);
        let mut tokens = Vec::new();
        while let Some(token) = lexer.next_token().ok()? {
            tokens.push(token);
        }
        let first = tokens.iter().position(|t| t.start == value.start)?;
        let last = first + tokens[first..].iter().position(|t| t.end == value.end)?;
        Some(Self {
            tokens,
            first,
            last,
        })
    }

    /// The token `back` places before the value.
    fn before(&self, back: usize) -> Option<&Spanned<Token<'a>>> {
        self.tokens.get(self.first.checked_sub(back)?)
    }

    /// The token straight after the value.
    fn after(&self) -> Option<&Spanned<Token<'a>>> {
        self.tokens.get(self.last + 1)
    }

    /// The token just inside the value's closing bracket or brace.
    fn last_inside(&self) -> Option<&Spanned<Token<'a>>> {
        self.tokens.get(self.last.checked_sub(1)?)
    }
}

fn is_comma(token: &&Spanned<Token<'_>>) -> bool {
    token.value == Token::Comma
}

/// `src` with `start..end` replaced by `parts`, or `None` if the range is not
/// one that can be cut out of it.
fn splice(src: &str, start: usize, end: usize, parts: &[&str]) -> Option<String> {
    if start > end {
        return None;
    }
    let added: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = String::with_capacity(src.len() + added);
    out.push_str(src.get(..start)?);
    for part in parts {
        out.push_str(part);
    }
    out.push_str(src.get(end..)?);
    Some(out)
}

/// `path` extended by one more step.
fn extended<'a>(path: &[Step<'a>], step: Step<'a>) -> Vec<Step<'a>> {
    let mut out = Vec::with_capacity(path.len() + 1);
    out.extend_from_slice(path);
    out.push(step);
    out
}

/// Replace the value at `path` with `value`, returning the new document.
pub fn replace(src: &str, path: &[Step<'_>], value: &str) -> Option<String> {
    let span = locate(src, path)?;
    splice(src, span.start, span.end, &[value])
}

/// Delete the array element at `path`, which must end in a [`Step::Index`],
/// along with one adjacent comma so the result is still valid.
pub fn remove(src: &str, path: &[Step<'_>]) -> Option<String> {
    if !matches!(path.last()?, Step::Index(_)) {
        return None;
    }
    let span = locate(src, path)?;
    let around = Around::new(src, span)?;
    let (start, end) = match around.after().filter(is_comma) {
        Some(comma) => (span.start, comma.end),
        None => (
            around
                .before(1)
                .filter(is_comma)
                .map_or(span.start, |c| c.start),
            span.end,
        ),
    };
    splice(src, start, end, &[])
}

/// Remove `key` from the object at `path`, or `None` if it has no such key.
///
/// The key, its value and one adjacent comma go, which is how a widget
/// returns to inheriting a setting [`set`] once gave it.
pub fn unset(src: &str, path: &[Step<'_>], key: &str) -> Option<String> {
    let value = locate(src, &extended(path, Step::Key(key)))?;
    let around = Around::new(src, value)?;
    let bytes = src.as_bytes();
    // The key is two tokens back, past the colon.
    let start = around.before(2)?.start;

    let (start, end) = match around.after().filter(is_comma) {
        Some(comma) => {
            // The whitespace after the comma goes too when there is
            // whitespace before the key, so the key that follows keeps one
            // gap and not both; after a bare brace there is none to double.
            let spaced = start > 0 && is_space(bytes[start - 1]);
            let mut end = comma.end;
            while spaced && bytes.get(end).is_some_and(|b| is_space(*b)) {
                end += 1;
            }
            (start, end)
        }
        None => (
            around.before(3).filter(is_comma).map_or(start, |c| c.start),
            value.end,
        ),
    };
    splice(src, start, end, &[])
}

/// Set `key` on the object at `path` to `value`, adding it if it is absent.
///
/// A new key goes straight after the opening brace: the end of a widget is
/// where its `children` are, and a property appended there is one nobody
/// finds again.
pub fn set(src: &str, path: &[Step<'_>], key: &str, value: &str) -> Option<String> {
    if let Some(span) = locate(src, &extended(path, Step::Key(key))) {
        return splice(src, span.start, span.end, &[value]);
    }

    let span = locate(src, path)?;
    let around = Around::new(src, span)?;
    if around.tokens[around.first].value != Token::LBrace {
        return None;
    }
    let at = span.start + 1;
    // An empty object must not gain a trailing comma: the format tolerates
    // one, but a file the editor touched should not collect punctuation
    // nobody typed.
    let empty = around.last == around.first + 1;
    let comma = if empty { "" } else { "," };
    splice(src, at, at, &["\"", key, "\": ", value, comma])
}

/// Insert `value` before element `index` of the array at `path`; an index at
/// or past the end appends it.
pub fn insert(src: &str, path: &[Step<'_>], index: usize, value: &str) -> Option<String> {
    if let Some(next) = locate(src, &extended(path, Step::Index(index))) {
        return splice(src, next.start, next.start, &[value, ", "]);
    }

    let span = locate(src, path)?;
    let around = Around::new(src, span)?;
    if around.tokens[around.first].value != Token::LBracket {
        return None;
    }
    let last = around.last_inside()?;
    // After a trailing comma, or into an empty array, the separator is
    // already there or not wanted.
    let separator = if matches!(last.value, Token::LBracket | Token::Comma) {
        ""
    } else {
        ", "
    };
    splice(src, last.end, last.end, &[separator, value])
}

/// Insert `value` as a new last element of the array at `path`.
pub fn append(src: &str, path: &[Step<'_>], value: &str) -> Option<String> {
    let span = locate(src, path)?;
    let around = Around::new(src, span)?;
    if around.tokens[around.first].value != Token::LBracket {
        return None;
    }
    let close = span.end.checked_sub(1)?;
    let last = around.last_inside()?;
    match last.value {
        Token::LBracket => splice(src, close, close, &[value]),
        Token::Comma => splice(src, last.end, last.end, &[value]),
        _ => splice(src, last.end, last.end, &[", ", value]),
    }
}

#[cfg(test)]
mod tests;
