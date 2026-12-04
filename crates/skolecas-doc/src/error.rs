use std::path::PathBuf;

use skolecas_expr::{Message, msg};

use crate::FormatVersion;

/// Står først i meldingen når en liste avvises under lesingen; serde bærer bare tekst.
pub(crate) const LIST_LIMIT: &str = "list-limit:";

/// Feil ved lagring og lasting. Tekstene står i feilkatalogen ([`skolecas_expr::Message`]).
#[derive(Debug)]
pub enum DocError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Meldingen fra arkivlesingen.
    Archive(String),
    MissingDocument,
    Json(serde_json::Error),
    Invalid(Message),
    TooLarge(Message),
    NewerVersion {
        found: FormatVersion,
    },
}

impl DocError {
    pub fn message(&self) -> Message {
        match self {
            DocError::Io { path, source } => {
                // Egne meldinger er koder; resten er meldingen fra operativsystemet.
                let own = source.get_ref().and_then(|e| e.downcast_ref::<Message>());
                let reason = match own {
                    Some(message) => message.clone(),
                    None => msg!("raw", text = source.to_string()),
                };
                msg!("file.io", path = path.display().to_string(), reason = reason)
            }
            DocError::Archive(reason) => msg!("file.archive", reason = reason),
            DocError::MissingDocument => msg!("file.missingDocument"),
            DocError::Json(e) => {
                let text = e.to_string();
                match text.strip_prefix(LIST_LIMIT) {
                    Some(rest) => {
                        let max: String = rest.chars().take_while(char::is_ascii_digit).collect();
                        msg!("file.listTooLong", max = max)
                    }
                    None => msg!("file.json", reason = text),
                }
            }
            DocError::Invalid(reason) => msg!("file.invalid", reason = reason.clone()),
            DocError::TooLarge(reason) => msg!("file.tooLarge", reason = reason.clone()),
            DocError::NewerVersion { found } => msg!(
                "file.newer",
                found = found.to_string(),
                major = FormatVersion::CURRENT.major.to_string()
            ),
        }
    }
}

impl std::fmt::Display for DocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for DocError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DocError::Io { source, .. } => Some(source),
            DocError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for DocError {
    fn from(e: serde_json::Error) -> Self {
        DocError::Json(e)
    }
}
