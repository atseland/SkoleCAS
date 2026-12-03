//! Feiltype for 3D-kjernen.

use skolecas_expr::EvalError;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SpaceError {
    /// Objektet kan ikke bygges av disse verdiene (sammenfallende punkter, nullvektor …).
    #[error("{0}")]
    Degenerate(&'static str),
    #[error("utsnittet i rommet er ugyldig")]
    InvalidView,
    #[error(transparent)]
    Eval(#[from] EvalError),
}
