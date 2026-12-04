//! Feil i celler og feil fra operasjoner på regnearket.

use skolecas_expr::{Message, msg};

/// Feilen en celle viser i stedet for en verdi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellError {
    Ref,
    DivZero,
    Name(Message),
    Cycle,
    Value(Message),
    Num,
    Syntax(Message),
}

impl CellError {
    /// Kortkoden som vises i cellen.
    pub fn code(&self) -> &'static str {
        match self {
            CellError::Ref => "#REF",
            CellError::DivZero => "#DIV/0",
            CellError::Name(_) => "#NAVN?",
            CellError::Cycle => "#SIRKEL",
            CellError::Value(_) => "#VERDI",
            CellError::Num => "#TALL",
            CellError::Syntax(_) => "#SYNTAKS",
        }
    }

    /// Forklaringen.
    pub fn message(&self) -> Message {
        match self {
            CellError::Ref => msg!("cell.ref"),
            CellError::DivZero => msg!("cell.divZero"),
            CellError::Cycle => msg!("cell.cycle"),
            CellError::Num => msg!("cell.num"),
            CellError::Name(m) | CellError::Value(m) | CellError::Syntax(m) => m.clone(),
        }
    }
}

/// En operasjon på regnearket kunne ikke utføres. Regnearket er da uendret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetError {
    OutOfBounds,
    UnterminatedQuote,
}

impl SheetError {
    pub fn message(&self) -> Message {
        match self {
            SheetError::OutOfBounds => msg!("sheet.outOfBounds"),
            SheetError::UnterminatedQuote => msg!("sheet.unterminatedQuote"),
        }
    }
}

impl std::fmt::Display for CellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for CellError {}

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for SheetError {}
