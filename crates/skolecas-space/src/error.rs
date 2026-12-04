//! Feiltype for 3D-kjernen.

use skolecas_expr::{EvalError, Message, msg};

#[derive(Debug, Clone, PartialEq)]
pub enum SpaceError {
    /// Objektet kan ikke bygges av disse verdiene (sammenfallende punkter, nullvektor …).
    Degenerate(Message),
    InvalidView,
    Eval(EvalError),
}

impl SpaceError {
    pub fn message(&self) -> Message {
        match self {
            SpaceError::Degenerate(m) => m.clone(),
            SpaceError::InvalidView => msg!("space.invalidView"),
            SpaceError::Eval(e) => e.message(),
        }
    }
}

impl std::fmt::Display for SpaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for SpaceError {}

impl From<EvalError> for SpaceError {
    fn from(e: EvalError) -> Self {
        SpaceError::Eval(e)
    }
}
