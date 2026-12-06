use skolecas_expr::{Message, msg};

use crate::{ObjectId, ObjectKind};

/// Feil fra konstruksjonsoperasjoner. En operasjon som feiler endrer ingenting. Tekstene står i
/// feilkatalogen ([`skolecas_expr::Message`]).
#[derive(Debug, Clone, PartialEq)]
pub enum GeoError {
    UnknownObject(ObjectId),
    UnknownName(String),
    /// Navn en inntasting bruker uten at de er definert, og som den ville laget glidere av hvis
    /// det var bedt om.
    UndefinedNames(Vec<String>),
    UnknownFunction(String),
    Arity(String),
    NameInUse(String),
    InvalidName(String),
    ReservedName(String),
    NameCaptured(String),
    WrongType {
        name: String,
        found: ObjectKind,
    },
    Cycle,
    /// Hvorfor uttrykket er ugyldig; et ledd uten stor forbokstav og punktum.
    InvalidExpression(Message),
    /// Hvorfor definisjonen er ugyldig, som over.
    InvalidDefinition(Message),
    Arguments {
        command: String,
        expected: Message,
        found: Message,
    },
    ToolInput(String),
    NotDraggable,
    NotFreeNumber,
    NoPendingValue,
    /// En hel melding, ferdig til visning.
    Symbolic(Message),
}

impl GeoError {
    pub fn message(&self) -> Message {
        match self {
            GeoError::UnknownObject(_) => msg!("notFound"),
            GeoError::UnknownName(n) => msg!("unknownName", name = n),
            GeoError::UndefinedNames(names) => {
                let list: Vec<String> = names.clone();
                match list.len() {
                    1 => msg!("geo.undefinedName", names = list),
                    _ => msg!("geo.undefinedNames", names = list),
                }
            }
            GeoError::UnknownFunction(n) => msg!("unknownFunction", name = n),
            GeoError::Arity(n) => msg!("arity", name = n),
            GeoError::NameInUse(n) => msg!("nameTaken", name = n),
            GeoError::InvalidName(n) => msg!("invalidName", name = n),
            GeoError::ReservedName(n) => msg!("reservedName", name = n),
            GeoError::NameCaptured(n) => msg!("geo.nameCaptured", name = n),
            GeoError::WrongType { name, found } => {
                msg!("geo.wrongType", name = name, found = found.description())
            }
            GeoError::Cycle => msg!("geo.cycle"),
            // En hel setning og forklaringen om desimaltegn står for seg selv.
            GeoError::InvalidExpression(m) | GeoError::InvalidDefinition(m)
                if m.is_sentence() || m.decimal_comma().is_some() =>
            {
                m.clone()
            }
            GeoError::InvalidExpression(m) => msg!("geo.invalidExpression", reason = m.clone()),
            GeoError::InvalidDefinition(m) => msg!("geo.invalidDefinition", reason = m.clone()),
            GeoError::Arguments { command, expected, found } => msg!(
                "geo.arguments",
                command = command,
                expected = expected.clone(),
                found = found.clone()
            ),
            GeoError::ToolInput(n) => msg!("geo.toolInput", name = n),
            GeoError::NotDraggable => msg!("geo.notDraggable"),
            GeoError::NotFreeNumber => msg!("geo.notFreeNumber"),
            GeoError::NoPendingValue => msg!("geo.noPendingValue"),
            GeoError::Symbolic(m) => m.clone(),
        }
    }
}

impl std::fmt::Display for GeoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for GeoError {}

/// Antall argumenter slik det står i feilmeldingene.
pub(crate) fn argument_count(count: usize) -> Message {
    match count {
        1 => msg!("found.one"),
        n => msg!("found.many", count = n),
    }
}
