//! Tall, tekster og hevet skrift.

use super::{Lexer, Tok, char_at, integer, take_while};
use crate::lexical::superscript;
use crate::{Number, ParseError, Span, msg};

impl Lexer<'_> {
    pub(super) fn number(&mut self, start: usize) -> Result<usize, ParseError> {
        let digit = |c: char| c.is_ascii_digit();
        let int_end = take_while(self.src, start, digit);
        if char_at(self.src, int_end) != Some('.') {
            let tok = Tok::Num(integer(&self.src[start..int_end]));
            self.push(tok, start, int_end);
            return Ok(int_end);
        }
        let end = take_while(self.src, int_end + 1, digit);
        if end == int_end + 1 {
            return Err(ParseError::new(msg!("parse.digitsAfterPoint"), Span::new(start, end)));
        }
        if char_at(self.src, end) == Some('.') {
            return Err(ParseError::new(msg!("parse.twoPoints"), Span::new(start, end + 1)));
        }
        let text = &self.src[start..end];
        let value: f64 = text.parse().unwrap_or(f64::INFINITY);
        if !value.is_finite() {
            return Err(ParseError::new(msg!("parse.numberTooBig"), Span::new(start, end)));
        }
        self.push(Tok::Num(Number::Decimal { value, text: text.to_owned() }), start, end);
        Ok(end)
    }

    pub(super) fn string(&mut self, start: usize) -> Result<usize, ParseError> {
        let mut text = String::new();
        let mut chars = self.src[start + 1..].char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    let end = start + 1 + i + 1;
                    self.push(Tok::Str(text), start, end);
                    return Ok(end);
                }
                '\\' => match chars.next() {
                    Some((_, e)) => text.push(e),
                    None => break,
                },
                c => text.push(c),
            }
        }
        Err(ParseError::new(msg!("parse.unterminatedText"), Span::new(start, self.src.len())))
    }

    pub(super) fn superscripts(&mut self, start: usize) -> Result<usize, ParseError> {
        let end = take_while(self.src, start, |c| superscript(c).is_some());
        let plain: String = self.src[start..end].chars().filter_map(superscript).collect();
        let (negative, digits) = match plain.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, plain.as_str()),
        };
        let valid =
            digits == "n" || (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
        if !valid {
            return Err(ParseError::new(msg!("parse.superscript"), Span::new(start, end)));
        }
        self.push(Tok::Super { digits: digits.to_owned(), negative }, start, end);
        Ok(end)
    }
}
