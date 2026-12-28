// SPDX-License-Identifier: GPL-3.0-only
//! Finding where a value lives in the source text.
//!
//! The editor edits text, not a tree: changing one property rewrites exactly
//! the bytes it occupies, which is what preserves comments, formatting and key
//! order. The text is re-lexed on each lookup rather than spans being recorded
//! by the parser, because a span on every node would cost the bare-metal side
//! memory it never uses.

use alloc::vec::Vec;

use super::lex::{Lexer, Spanned, Token};
use super::value::Span;

/// One step along a path into a document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step<'a> {
    /// A key in an object.
    Key(&'a str),
    /// An index in an array.
    Index(usize),
}

/// The source span of the value at `path`, or `None` if there is no such path
/// or the lexer rejects the input.
pub fn locate(src: &str, path: &[Step<'_>]) -> Option<Span> {
    let mut lexer = Lexer::new(src);
    let mut tokens: Vec<Spanned<Token>> = Vec::new();
    while let Some(token) = lexer.next_token().ok()? {
        tokens.push(token);
    }

    // The first token of the value the path has reached so far.
    let mut i = 0;
    for step in path {
        i = match *step {
            Step::Key(key) => member(&tokens, i, key)?,
            Step::Index(n) => element(&tokens, i, n)?,
        };
    }

    let start = tokens.get(i)?.start;
    let after = skip_value(&tokens, i)?;
    let end = tokens.get(after.checked_sub(1)?)?.end;
    Some(Span { start, end })
}

fn is(tokens: &[Spanned<Token>], i: usize, want: &Token) -> bool {
    tokens.get(i).is_some_and(|t| t.value == *want)
}

/// The first token of the value under `key` in the object opening at `at`.
fn member(tokens: &[Spanned<Token>], at: usize, key: &str) -> Option<usize> {
    if !is(tokens, at, &Token::LBrace) {
        return None;
    }
    let mut i = at + 1;
    loop {
        // The closing brace lands here too, after the last entry or a
        // trailing comma, and is not a key.
        let name = match &tokens.get(i)?.value {
            Token::Str(s) => *s,
            Token::OwnedStr(s) => s.as_str(),
            _ => return None,
        };
        if !is(tokens, i + 1, &Token::Colon) {
            return None;
        }
        if name == key {
            return Some(i + 2);
        }
        i = skip_value(tokens, i + 2)?;
        if !is(tokens, i, &Token::Comma) {
            return None;
        }
        i += 1;
    }
}

/// The first token of element `n` of the array opening at `at`.
fn element(tokens: &[Spanned<Token>], at: usize, n: usize) -> Option<usize> {
    if !is(tokens, at, &Token::LBracket) {
        return None;
    }
    let mut i = at + 1;
    for _ in 0..n {
        if is(tokens, i, &Token::RBracket) {
            return None;
        }
        i = skip_value(tokens, i)?;
        if !is(tokens, i, &Token::Comma) {
            return None;
        }
        i += 1;
        // A trailing comma is not another element.
        if is(tokens, i, &Token::RBracket) {
            return None;
        }
    }
    Some(i)
}

/// The index just past the value starting at `i`, or `None` if the input runs
/// out inside it.
fn skip_value(tokens: &[Spanned<Token>], i: usize) -> Option<usize> {
    match tokens.get(i)?.value {
        Token::LBrace | Token::LBracket => {}
        // Where a value should start: an empty array, or a key with nothing
        // after its colon.
        Token::RBrace | Token::RBracket | Token::Comma | Token::Colon => return None,
        _ => return Some(i + 1),
    }
    let mut depth: usize = 1;
    let mut j = i + 1;
    loop {
        match tokens.get(j)?.value {
            Token::LBrace | Token::LBracket => depth += 1,
            Token::RBrace | Token::RBracket => {
                depth -= 1;
                if depth == 0 {
                    return Some(j + 1);
                }
            }
            _ => {}
        }
        j += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"{
  // a comment, which must survive being spliced around
  "width": 320,
  "height": 160,
  "root": {
    "type": "panel",
    "rect": [0, 0, 320, 160],
    "children": [
      { "type": "bar", "rect": [1, 2, 3, 4], "name": "first" },
      { "type": "label", "rect": [5, 6, 7, 8], "text": "hi",
        "children": [ { "type": "frame", "rect": [9, 9, 9, 9] } ] },
    ],
  },
}"#;

    fn text(path: &[Step<'_>]) -> Option<&'static str> {
        locate(DOC, path).map(|s| &DOC[s.start..s.end])
    }

    #[test]
    fn an_empty_path_is_the_whole_document() {
        let s = locate(DOC, &[]).unwrap();
        assert_eq!(s.start, 0);
        assert_eq!(s.end, DOC.len());
    }

    #[test]
    fn a_top_level_scalar() {
        assert_eq!(text(&[Step::Key("width")]), Some("320"));
        assert_eq!(text(&[Step::Key("height")]), Some("160"));
    }

    #[test]
    fn a_nested_object() {
        let got = text(&[Step::Key("root"), Step::Key("type")]).unwrap();
        assert_eq!(got, "\"panel\"");
    }

    #[test]
    fn an_array_is_returned_whole() {
        let got = text(&[Step::Key("root"), Step::Key("rect")]).unwrap();
        assert_eq!(got, "[0, 0, 320, 160]");
    }

    #[test]
    fn an_array_element() {
        let p = [Step::Key("root"), Step::Key("rect"), Step::Index(2)];
        assert_eq!(text(&p), Some("320"));
    }

    #[test]
    fn a_child_by_index() {
        let p = [
            Step::Key("root"),
            Step::Key("children"),
            Step::Index(0),
            Step::Key("name"),
        ];
        assert_eq!(text(&p).unwrap(), "\"first\"");
    }

    #[test]
    fn the_second_child_is_not_the_first() {
        // Skipping a value has to skip the whole nested structure, not just
        // its opening token, or every later index is off.
        let p = [
            Step::Key("root"),
            Step::Key("children"),
            Step::Index(1),
            Step::Key("text"),
        ];
        assert_eq!(text(&p).unwrap(), "\"hi\"");
    }

    #[test]
    fn a_deeply_nested_child() {
        let p = [
            Step::Key("root"),
            Step::Key("children"),
            Step::Index(1),
            Step::Key("children"),
            Step::Index(0),
            Step::Key("rect"),
        ];
        assert_eq!(text(&p).unwrap(), "[9, 9, 9, 9]");
    }

    #[test]
    fn comments_do_not_shift_the_span() {
        // The comment sits between the brace and "width"; a locator that
        // counted raw bytes rather than tokens would land inside it.
        let s = locate(DOC, &[Step::Key("width")]).unwrap();
        assert_eq!(&DOC[s.start..s.end], "320");
    }

    #[test]
    fn a_trailing_comma_does_not_hide_the_last_entry() {
        let p = [Step::Key("root"), Step::Key("children"), Step::Index(1)];
        let last = text(&p).unwrap();
        assert!(last.starts_with(r#"{ "type": "label""#), "{last}");
        assert!(last.ends_with("] }"), "{last}");
    }

    #[test]
    fn a_missing_key_is_none() {
        assert_eq!(locate(DOC, &[Step::Key("nonexistent")]), None);
        assert_eq!(locate(DOC, &[Step::Key("root"), Step::Key("nope")]), None);
    }

    #[test]
    fn an_out_of_range_index_is_none() {
        let p = [Step::Key("root"), Step::Key("children"), Step::Index(9)];
        assert_eq!(locate(DOC, &p), None);
    }

    #[test]
    fn indexing_an_object_or_keying_an_array_is_none() {
        assert_eq!(locate(DOC, &[Step::Index(0)]), None);
        assert_eq!(
            locate(DOC, &[Step::Key("root"), Step::Key("rect"), Step::Key("x")]),
            None
        );
    }

    #[test]
    fn unparseable_input_is_none_rather_than_a_panic() {
        for bad in ["", "{", "{\"a\"", "@@@", "{\"a\": }"] {
            assert_eq!(locate(bad, &[Step::Key("a")]), None, "{bad:?}");
        }
    }

    #[test]
    fn every_prefix_of_the_document_is_handled() {
        for i in 0..=DOC.len() {
            if DOC.is_char_boundary(i) {
                let _ = locate(&DOC[..i], &[Step::Key("root"), Step::Key("rect")]);
            }
        }
    }

    #[test]
    fn a_located_span_can_be_spliced_without_disturbing_the_rest() {
        // The property that matters: replace the bytes, and everything else --
        // including the comment -- is byte-identical.
        let s = locate(DOC, &[Step::Key("root"), Step::Key("rect")]).unwrap();
        let mut out = alloc::string::String::new();
        out.push_str(&DOC[..s.start]);
        out.push_str("[1, 2, 3, 4]");
        out.push_str(&DOC[s.end..]);
        assert!(out.contains("// a comment, which must survive"));
        assert!(out.contains("[1, 2, 3, 4]"));
        assert!(!out.contains("[0, 0, 320, 160]"));
        // And it still parses.
        crate::scene::parse(&out).expect("spliced document must parse");
    }
}
