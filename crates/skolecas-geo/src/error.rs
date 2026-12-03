use crate::{ObjectId, ObjectKind};

/// Feil fra konstruksjonsoperasjoner. En operasjon som feiler endrer ingenting.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GeoError {
    #[error("objektet {0:?} finnes ikke")]
    UnknownObject(ObjectId),
    #[error("ukjent navn «{0}»")]
    UnknownName(String),
    #[error("ukjent funksjon «{0}»")]
    UnknownFunction(String),
    #[error("feil antall argumenter til «{0}»")]
    Arity(String),
    #[error("navnet «{0}» er allerede i bruk")]
    NameInUse(String),
    #[error("«{0}» kan ikke brukes som navn")]
    InvalidName(String),
    // --- kommandonavn ---
    #[error("«{0}» er navnet på en kommando og kan ikke brukes på et objekt")]
    ReservedName(String),
    #[error("navnet «{0}» ville kollidert med en funksjonsvariabel")]
    NameCaptured(String),
    #[error("«{name}» er {found}, som ikke kan brukes her")]
    WrongType { name: String, found: ObjectKind },
    #[error("definisjonen ville gjort at objektet avhenger av seg selv")]
    Cycle,
    #[error("ugyldig uttrykk: {0}")]
    InvalidExpression(String),
    #[error("ugyldig definisjon: {0}")]
    InvalidDefinition(&'static str),
    // --- inline ---
    #[error("«{command}» forventer {expected}, fikk {found}")]
    Arguments { command: String, expected: &'static str, found: String },
    // --- custom tools ---
    #[error("punktet «{0}» er verken blant inndataene eller avhengig av dem")]
    ToolInput(String),
    #[error("objektet kan ikke dras")]
    NotDraggable,
    #[error("objektet er ikke et fritt tall")]
    NotFreeNumber,
    #[error("verktøyet venter ikke på en verdi")]
    NoPendingValue,
    /// Meldingen fra den symbolske motoren, ferdig til visning.
    #[error("{0}")]
    Symbolic(String),
}
