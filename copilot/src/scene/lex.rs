// SPDX-License-Identifier: GPL-3.0-only
//! Tokeniser for the scene format: JSON with `//` and `/* */` comments.
//!
//! Trailing commas are the parser's to forgive; here a comma is only a comma.

use alloc::string::String;

/// A lexical token produced by the [`Lexer`].
#[derive(Debug, Clone, PartialEq)]
pub enum Token<'a> {
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `:`
    Colon,
    /// `,`
    Comma,
    /// A string literal that required no escape decoding (borrowed from source).
    Str(&'a str),
    /// A string literal that contained escapes and was decoded into an owned `String`.
    OwnedStr(String),
    /// An integer value that fits in `i64`.
    Int(i64),
    /// A floating-point value, or an integer too large for `i64`.
    Float(f64),
    /// The literal `true`.
    True,
    /// The literal `false`.
    False,
    /// The literal `null`.
    Null,
}

/// A token (or any value) annotated with its source position.
#[derive(Debug, Clone)]
pub struct Spanned<T> {
    /// Byte offset of the token's first character, for a tool splicing the
    /// text; line and column are for a person reading an error.
    pub start: usize,
    /// Byte offset just past the token's last character.
    pub end: usize,
    /// The inner value.
    pub value: T,
    /// 1-based line number where the token starts.
    pub line: u32,
    /// 1-based column number where the token starts.
    pub col: u32,
}

/// Errors that can occur during lexing.
#[derive(Debug, Clone, PartialEq)]
pub enum LexError {
    /// A string literal was not terminated before end of input.
    UnterminatedString {
        /// Line where the string started.
        line: u32,
        /// Column where the string started.
        col: u32,
    },
    /// A block comment was not terminated before end of input.
    UnterminatedComment {
        /// Line where the comment started.
        line: u32,
        /// Column where the comment started.
        col: u32,
    },
    /// An invalid escape sequence was encountered inside a string.
    BadEscape {
        /// Line of the backslash.
        line: u32,
        /// Column of the backslash.
        col: u32,
    },
    /// A number literal does not conform to the JSON grammar.
    BadNumber {
        /// Line where the number started.
        line: u32,
        /// Column where the number started.
        col: u32,
    },
    /// A character that cannot begin any token was encountered.
    UnexpectedChar {
        /// The offending character.
        ch: char,
        /// Line of the character.
        line: u32,
        /// Column of the character.
        col: u32,
    },
}

/// A streaming lexer over a JSON-superset source string.
pub struct Lexer<'a> {
    src: &'a str,
    /// Byte offset of the next character to read.
    pos: usize,
    /// Current 1-based line.
    line: u32,
    /// Current 1-based column.
    col: u32,
}

impl<'a> Lexer<'a> {
    /// Create a new lexer over `src`.
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    /// The character after the one [`Self::peek`] returns.
    fn peek_second(&self) -> Option<char> {
        self.src[self.pos..].chars().nth(1)
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), LexError> {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\r' | '\n') => {
                    self.advance();
                }
                Some('/') => match self.peek_second() {
                    Some('/') => {
                        // The newline is left for the arm above, which is the
                        // one that counts lines.
                        while self.peek().is_some_and(|c| c != '\n') {
                            self.advance();
                        }
                    }
                    Some('*') => self.skip_block_comment()?,
                    _ => {
                        let (line, col) = (self.line, self.col);
                        self.advance();
                        return Err(LexError::UnexpectedChar { ch: '/', line, col });
                    }
                },
                _ => return Ok(()),
            }
        }
    }

    /// Skip a block comment, with the cursor on its opening `/*`.
    fn skip_block_comment(&mut self) -> Result<(), LexError> {
        let (line, col) = (self.line, self.col);
        self.advance();
        self.advance();
        loop {
            match self.advance() {
                None => return Err(LexError::UnterminatedComment { line, col }),
                Some('*') if self.peek() == Some('/') => {
                    self.advance();
                    return Ok(());
                }
                Some(_) => {}
            }
        }
    }

    /// Lex the next token, or return `Ok(None)` at end of input.
    pub fn next_token(&mut self) -> Result<Option<Spanned<Token<'a>>>, LexError> {
        self.skip_whitespace_and_comments()?;

        let (line, col) = (self.line, self.col);
        let start = self.pos;
        let Some(ch) = self.peek() else {
            return Ok(None);
        };

        let value = match ch {
            '{' => self.punctuation(Token::LBrace),
            '}' => self.punctuation(Token::RBrace),
            '[' => self.punctuation(Token::LBracket),
            ']' => self.punctuation(Token::RBracket),
            ':' => self.punctuation(Token::Colon),
            ',' => self.punctuation(Token::Comma),
            't' => self.keyword("true", Token::True)?,
            'f' => self.keyword("false", Token::False)?,
            'n' => self.keyword("null", Token::Null)?,
            '"' => self.lex_string()?,
            '-' | '0'..='9' => self.lex_number()?,
            other => {
                self.advance();
                return Err(LexError::UnexpectedChar {
                    ch: other,
                    line,
                    col,
                });
            }
        };

        Ok(Some(Spanned {
            start,
            end: self.pos,
            value,
            line,
            col,
        }))
    }

    fn punctuation(&mut self, token: Token<'a>) -> Token<'a> {
        self.advance();
        token
    }

    /// Consume `word`, whose first character is under the cursor.
    fn keyword(&mut self, word: &str, token: Token<'a>) -> Result<Token<'a>, LexError> {
        for expected in word.chars() {
            let (line, col) = (self.line, self.col);
            let found = self.advance();
            if found != Some(expected) {
                return Err(LexError::UnexpectedChar {
                    ch: found.unwrap_or('\0'),
                    line,
                    col,
                });
            }
        }
        Ok(token)
    }

    /// Lex a string literal, with the cursor on its opening quote.
    fn lex_string(&mut self) -> Result<Token<'a>, LexError> {
        let unterminated = LexError::UnterminatedString {
            line: self.line,
            col: self.col,
        };
        self.advance();
        let content_start = self.pos;
        // `None` until the first escape, so a plain string is borrowed from
        // the source and a scene full of them allocates nothing here.
        let mut decoded: Option<String> = None;

        loop {
            let at = self.pos;
            match self.peek() {
                // A raw newline ends a JSON string as surely as the end of
                // the input does.
                None | Some('\n') => return Err(unterminated),
                Some('"') => {
                    self.advance();
                    return Ok(match decoded {
                        Some(s) => Token::OwnedStr(s),
                        None => Token::Str(&self.src[content_start..at]),
                    });
                }
                Some('\\') => {
                    let bad = LexError::BadEscape {
                        line: self.line,
                        col: self.col,
                    };
                    self.advance();
                    let ch = match self.advance() {
                        None => return Err(unterminated),
                        Some(c @ ('"' | '\\' | '/')) => c,
                        Some('b') => '\u{0008}',
                        Some('f') => '\u{000C}',
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some('u') => self.unicode_escape().ok_or(bad)?,
                        Some(_) => return Err(bad),
                    };
                    decoded
                        .get_or_insert_with(|| String::from(&self.src[content_start..at]))
                        .push(ch);
                }
                Some(c) => {
                    self.advance();
                    if let Some(s) = decoded.as_mut() {
                        s.push(c);
                    }
                }
            }
        }
    }

    /// Decode a `\uXXXX` escape whose `u` is already consumed, pairing a high
    /// surrogate with the low one that must follow it.
    fn unicode_escape(&mut self) -> Option<char> {
        let high = self.hex4()?;
        if !(0xD800..=0xDBFF).contains(&high) {
            // A lone low surrogate is not a scalar value, so this refuses it.
            return char::from_u32(high);
        }
        if self.advance() != Some('\\') || self.advance() != Some('u') {
            return None;
        }
        let low = self.hex4()?;
        if !(0xDC00..=0xDFFF).contains(&low) {
            return None;
        }
        char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut value = 0;
        for _ in 0..4 {
            value = value * 16 + self.advance()?.to_digit(16)?;
        }
        Some(value)
    }

    /// Consume a run of digits, returning whether there was at least one.
    fn digits(&mut self) -> bool {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.advance();
        }
        self.pos > start
    }

    /// Lex a number, with the cursor on its sign or first digit.
    fn lex_number(&mut self) -> Result<Token<'a>, LexError> {
        let bad = LexError::BadNumber {
            line: self.line,
            col: self.col,
        };
        let start = self.pos;

        if self.peek() == Some('-') {
            self.advance();
        }
        if self.peek() == Some('0') {
            self.advance();
            // JSON allows no leading zeros.
            if self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Err(bad);
            }
        } else if !self.digits() {
            return Err(bad);
        }

        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.advance();
            if !self.digits() {
                return Err(bad);
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            is_float = true;
            self.advance();
            if matches!(self.peek(), Some('+' | '-')) {
                self.advance();
            }
            if !self.digits() {
                return Err(bad);
            }
        }

        let text = &self.src[start..self.pos];
        if !is_float && let Ok(i) = text.parse::<i64>() {
            return Ok(Token::Int(i));
        }
        // An integer too large for `i64` lands here too, as a float, rather
        // than wrapping. Every reader narrows a real to `f32`, and one past
        // that range would arrive as an infinity nothing downstream can scale
        // or clamp, so it is refused here.
        match text.parse::<f64>() {
            Ok(f) if (f as f32).is_finite() => Ok(Token::Float(f)),
            _ => Err(bad),
        }
    }
}

#[cfg(test)]
mod tests;
