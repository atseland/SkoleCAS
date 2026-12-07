//! Feiltypene til den symbolske motoren. Tekstene står i feilkatalogen
//! ([`skolecas_expr::Message`]).

use skolecas_expr::{EvalError, Message, msg};

/// Feil fra den symbolske motoren.
#[derive(Debug, Clone, PartialEq)]
pub enum CasError {
    Undefined,
    TooLarge,
    InvalidInput(Message),
    Unsupported(Message),
    UnknownCommand(String),
    /// `command` slik den ble skrevet; `name` og `parameters` er slik den skal brukes.
    Arguments {
        command: String,
        name: &'static str,
        parameters: Vec<Message>,
        /// Hvor mange av parameterne som står foran semikolonet, om kommandoen har valg.
        main: Option<usize>,
    },
    AmbiguousVariable,
    CannotSolve,
    CannotIntegrate,
    CannotDifferentiate(String),
    DivergentIntegral,
    NoLimit,
    Eval(EvalError),
}

impl CasError {
    pub fn message(&self) -> Message {
        match self {
            CasError::Undefined => msg!("cas.undefined"),
            CasError::TooLarge => msg!("cas.tooLarge"),
            CasError::InvalidInput(m) | CasError::Unsupported(m) => m.clone(),
            CasError::UnknownCommand(name) => msg!("cas.unknownCommand", name = name),
            CasError::Arguments { command, name, parameters, main: Some(main) }
                if *main < parameters.len() =>
            {
                msg!(
                    "cas.usageOptions",
                    command = command,
                    name = *name,
                    parameters = parameters[..*main].to_vec(),
                    options = parameters[*main..].to_vec()
                )
            }
            CasError::Arguments { command, name, parameters, .. } => {
                msg!("cas.usage", command = command, name = *name, parameters = parameters.clone())
            }
            CasError::AmbiguousVariable => msg!("cas.ambiguousVariable"),
            CasError::CannotSolve => msg!("cas.cannotSolve"),
            CasError::CannotIntegrate => msg!("cas.cannotIntegrate"),
            CasError::CannotDifferentiate(name) => msg!("cas.cannotDifferentiate", name = name),
            CasError::DivergentIntegral => msg!("cas.divergentIntegral"),
            CasError::NoLimit => msg!("cas.noLimit"),
            CasError::Eval(e) => msg!("cas.eval", reason = e.message()),
        }
    }
}

impl std::fmt::Display for CasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for CasError {}

impl From<EvalError> for CasError {
    fn from(e: EvalError) -> Self {
        CasError::Eval(e)
    }
}

/// Resultattype for den symbolske motoren.
pub type Result<T> = std::result::Result<T, CasError>;

pub(crate) fn invalid<T>(message: Message) -> Result<T> {
    Err(CasError::InvalidInput(message))
}

pub(crate) fn unsupported<T>(message: Message) -> Result<T> {
    Err(CasError::Unsupported(message))
}
