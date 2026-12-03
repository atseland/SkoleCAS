use std::path::PathBuf;

use crate::FormatVersion;

/// Feil ved lagring og lasting. Meldingene kan vises direkte til brukeren.
#[derive(Debug, thiserror::Error)]
pub enum DocError {
    #[error("Kunne ikke lese eller skrive «{}»: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Filen er skadet eller er ikke en SkoleCAS-fil: {0}")]
    Archive(String),
    #[error("Filen mangler document.json og kan ikke åpnes som et SkoleCAS-dokument")]
    MissingDocument,
    #[error("Innholdet i dokumentet er ugyldig: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Ugyldig dokument: {0}")]
    Invalid(String),
    #[error("Dokumentet er for stort: {0}")]
    TooLarge(String),
    #[error(
        "Filen er laget med en nyere versjon av SkoleCAS (filformat {found}). \
         Denne versjonen støtter filformat {}.x. Oppdater SkoleCAS for å åpne filen.",
        FormatVersion::CURRENT.major
    )]
    NewerVersion { found: FormatVersion },
}
