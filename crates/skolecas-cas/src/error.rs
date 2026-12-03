//! Feiltyper med meldinger på norsk.

use skolecas_expr::EvalError;

/// Feil fra den symbolske motoren.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CasError {
    #[error("Uttrykket er ikke definert (for eksempel divisjon med null).")]
    Undefined,
    #[error("Uttrykket er for stort til å regnes ut.")]
    TooLarge,
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("Ukjent kommando «{0}».")]
    UnknownCommand(String),
    #[error("Feil bruk av «{command}». Bruk: {usage}")]
    Arguments { command: String, usage: &'static str },
    #[error("Oppgi hvilken variabel det gjelder.")]
    AmbiguousVariable,
    #[error("Klarte ikke å løse likningen symbolsk. Prøv NLøs.")]
    CannotSolve,
    #[error("Fant ingen antiderivert med de metodene som er støttet.")]
    CannotIntegrate,
    #[error("Kan ikke derivere «{0}».")]
    CannotDifferentiate(String),
    #[error("Integralet er uegentlig eller divergerer i intervallet.")]
    DivergentIntegral,
    #[error("Grenseverdien finnes ikke, eller kunne ikke bestemmes.")]
    NoLimit,
    #[error("Kan ikke regne ut tallverdien: {0}.")]
    Eval(#[from] EvalError),
}

/// Resultattype for den symbolske motoren.
pub type Result<T> = std::result::Result<T, CasError>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(CasError::InvalidInput(message.into()))
}

pub(crate) fn unsupported<T>(message: impl Into<String>) -> Result<T> {
    Err(CasError::Unsupported(message.into()))
}
