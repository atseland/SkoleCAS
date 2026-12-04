//! Parsefeil.

use serde::{Deserialize, Serialize};

use crate::Message;

/// Halvåpent område i kildeteksten, i **byte** (UTF-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
}

/// Feil under tolkning.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ParseError {
    pub message: Message,
    pub span: Span,
}

impl ParseError {
    pub fn new(message: Message, span: Span) -> Self {
        ParseError { message, span }
    }

    /// Tallet skrevet med punktum, når feilen kommer av et desimalkomma.
    pub fn decimal_comma(&self) -> Option<&str> {
        self.message.decimal_comma()
    }
}

impl Message {
    /// Tallet skrevet med punktum, når meldingen er forklaringen om desimaltegn.
    pub fn decimal_comma(&self) -> Option<&str> {
        self.text_param("name").filter(|_| self.is("decimalComma"))
    }
}
