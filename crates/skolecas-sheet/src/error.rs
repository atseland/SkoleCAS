//! Feil i celler og feil fra operasjoner på regnearket.

/// Feilen en celle viser i stedet for en verdi.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CellError {
    #[error("referansen peker på en celle som ikke finnes")]
    Ref,
    #[error("deling på null")]
    DivZero,
    #[error("{0}")]
    Name(String),
    #[error("formelen viser til seg selv (sirkelreferanse)")]
    Cycle,
    #[error("{0}")]
    Value(String),
    #[error("resultatet er ikke definert som et reelt tall")]
    Num,
    #[error("{0}")]
    Syntax(String),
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

    /// Forklaring på norsk.
    pub fn message(&self) -> String {
        self.to_string()
    }
}

/// En operasjon på regnearket kunne ikke utføres. Regnearket er da uendret.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SheetError {
    #[error("innholdet får ikke plass innenfor A1:ZZ9999")]
    OutOfBounds,
    #[error("CSV-filen har en tekst som mangler avsluttende anførselstegn")]
    UnterminatedQuote,
}
