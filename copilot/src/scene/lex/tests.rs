// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the tokeniser.

use super::*;
use alloc::vec::Vec;

/// Drain the lexer, discarding spans. Most tests care only about the
/// token sequence; the ones that care about position ask for it directly.
fn lex(src: &str) -> Result<Vec<Token<'_>>, LexError> {
    let mut lx = Lexer::new(src);
    let mut out = Vec::new();
    while let Some(t) = lx.next_token()? {
        out.push(t.value);
    }
    Ok(out)
}

fn spans(src: &str) -> Result<Vec<(u32, u32)>, LexError> {
    let mut lx = Lexer::new(src);
    let mut out = Vec::new();
    while let Some(t) = lx.next_token()? {
        out.push((t.line, t.col));
    }
    Ok(out)
}

#[test]
fn empty_input_yields_nothing() {
    assert_eq!(lex("").unwrap(), &[]);
    assert_eq!(lex("   \n\t ").unwrap(), &[]);
}

#[test]
fn structural_tokens() {
    assert_eq!(
        lex("{}[],:").unwrap(),
        &[
            Token::LBrace,
            Token::RBrace,
            Token::LBracket,
            Token::RBracket,
            Token::Comma,
            Token::Colon
        ]
    );
}

#[test]
fn line_comments_are_skipped() {
    assert_eq!(lex("// gone\n1 // also gone").unwrap(), &[Token::Int(1)]);
}

#[test]
fn block_comments_are_skipped() {
    assert_eq!(
        lex("/* gone */ 1 /* also\ngone */").unwrap(),
        &[Token::Int(1)]
    );
}

#[test]
fn trailing_commas_are_just_commas() {
    // The lexer does not enforce grammar; it only has to emit the comma so
    // the parser can choose to forgive it.
    assert_eq!(
        lex("[1,]").unwrap(),
        &[
            Token::LBracket,
            Token::Int(1),
            Token::Comma,
            Token::RBracket
        ]
    );
}

#[test]
fn integers_and_floats_are_distinguished() {
    assert_eq!(lex("0").unwrap(), &[Token::Int(0)]);
    assert_eq!(lex("-7").unwrap(), &[Token::Int(-7)]);
    assert_eq!(lex("1.5").unwrap(), &[Token::Float(1.5)]);
    assert_eq!(lex("1e3").unwrap(), &[Token::Float(1000.0)]);
    assert_eq!(lex("-2.5E-3").unwrap(), &[Token::Float(-0.0025)]);
}

#[test]
fn an_integer_too_big_for_i64_becomes_a_float() {
    // Silently wrapping here would turn a coordinate into garbage.
    assert_eq!(lex("99999999999999999999").unwrap(), &[Token::Float(1e20)]);
}

#[test]
fn keywords() {
    assert_eq!(
        lex("true false null").unwrap(),
        &[Token::True, Token::False, Token::Null]
    );
}

#[test]
fn a_string_without_escapes_is_borrowed() {
    // The whole point of the borrow: a scene full of plain strings must
    // not allocate once per string.
    assert_eq!(lex(r#""plain""#).unwrap(), &[Token::Str("plain")]);
}

#[test]
fn escapes_decode() {
    let t = lex(r#""a\nb\t\"\\\/""#).unwrap();
    match &t[0] {
        Token::OwnedStr(s) => assert_eq!(s, "a\nb\t\"\\/"),
        other => panic!("escaped string should be owned, got {other:?}"),
    }
}

#[test]
fn unicode_escape_decodes() {
    let t = lex(r#""A\u00e9""#).unwrap();
    match &t[0] {
        Token::OwnedStr(s) => assert_eq!(s, "Aé"),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn surrogate_pair_decodes_to_one_char() {
    let t = lex(r#""\ud83d\ude00""#).unwrap();
    match &t[0] {
        Token::OwnedStr(s) => assert_eq!(s, "😀"),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn unterminated_string_is_an_error() {
    assert!(matches!(
        lex(r#""oops"#),
        Err(LexError::UnterminatedString { .. })
    ));
}

#[test]
fn unterminated_block_comment_is_an_error() {
    assert!(matches!(
        lex("/* forever"),
        Err(LexError::UnterminatedComment { .. })
    ));
}

#[test]
fn bad_escape_is_an_error() {
    assert!(matches!(lex(r#""\q""#), Err(LexError::BadEscape { .. })));
}

#[test]
fn truncated_unicode_escape_is_an_error() {
    assert!(lex(r#""\u12""#).is_err());
}

#[test]
fn lone_high_surrogate_is_an_error() {
    // A lone surrogate is not a scalar value; producing one would be an
    // invalid `char` and is exactly the case that tempts an unwrap.
    assert!(lex(r#""\ud83d""#).is_err());
}

#[test]
fn stray_character_is_an_error() {
    assert!(matches!(lex("@"), Err(LexError::UnexpectedChar { .. })));
}

#[test]
fn truncated_input_never_panics() {
    // Every prefix of a valid document must produce Ok or Err, never a
    // panic. This is the cheapest fuzzing there is and it catches the
    // "just index one more byte" class of bug.
    let doc = r#"{"a":[1,-2.5,true,null,"x\n"],/*c*/"b":{}}"#;
    for i in 0..=doc.len() {
        if doc.is_char_boundary(i) {
            let _ = lex(&doc[..i]);
        }
    }
}

#[test]
fn positions_are_one_based() {
    assert_eq!(spans("1").unwrap(), &[(1, 1)]);
}

#[test]
fn line_and_column_survive_a_multiline_comment() {
    // The reason positions exist at all: an error in a hand-edited scene
    // has to point at the right line, and a block comment is where naive
    // counting goes wrong.
    let got = spans("/* one\ntwo\nthree */ 42").unwrap();
    assert_eq!(got, &[(3, 10)]);
}

#[test]
fn column_resets_after_a_newline() {
    assert_eq!(spans("1\n  2").unwrap(), &[(1, 1), (2, 3)]);
}

#[test]
fn a_number_no_f32_can_hold_is_refused() {
    // 1e39 is finite as an `f64` and infinite once narrowed.
    for text in ["1e999", "-1e999", "1e39", "-1e39"] {
        assert_eq!(
            lex(text),
            Err(LexError::BadNumber { line: 1, col: 1 }),
            "{text}"
        );
    }
    assert_eq!(lex("3e38").unwrap(), &[Token::Float(3e38)]);
}

#[test]
fn a_misspelt_keyword_points_at_the_wrong_letter() {
    assert_eq!(
        lex("trux"),
        Err(LexError::UnexpectedChar {
            ch: 'x',
            line: 1,
            col: 4
        })
    );
}
