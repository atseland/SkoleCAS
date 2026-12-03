//! Parsefeil.

use serde::{Deserialize, Serialize};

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

/// Feil under tolkning, med norsk melding.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[error("{message}")]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl ParseError {
    pub(crate) fn new(message: impl Into<String>, span: Span) -> Self {
        ParseError { message: message.into(), span }
    }

    /// Tallet skrevet med punktum, når feilen kommer av et desimalkomma.
    pub fn decimal_comma(&self) -> Option<&str> {
        decimal_comma_of(&self.message)
    }
}

/// Som [`ParseError::decimal_comma`] for en melding som er sendt videre som tekst.
pub fn decimal_comma_of(message: &str) -> Option<&str> {
    message.strip_prefix(crate::decimal_comma::HINT).map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        rest[..end].trim_end_matches('.')
    })
}
