//! Python-delappens filer i dokumentet.
//!
//! I `document.json` står bare navnene og rekkefølgen. Teksten ligger i arkivet som egne
//! oppføringer, `python/main.py` og `python/<navn>`, så eleven kan pakke ut filen og finne
//! programmet som vanlige filer.

use serde::{Deserialize, Serialize};

use skolecas_expr::msg;

use crate::model::UnknownFields;
use crate::{DocError, limits};

/// Programmet; de andre filene er data og egne moduler.
pub const MAIN_PROGRAM: &str = "main.py";
/// Filtypene, i tillegg til `.py`, elevene kan ha ved siden av programmet.
pub const FILE_TYPES: [&str; 6] = ["py", "csv", "txt", "tsv", "json", "dat"];
/// Lengste filnavn før punktumet, i tegn.
pub const MAX_STEM_CHARS: usize = 40;
/// Mappen i arkivet.
pub(crate) const ENTRY_PREFIX: &str = "python/";

/// Er dette et navn en Python-fil kan ha? Bokstaver, sifre, `_`, `-` og mellomrom, så en av
/// filtypene. Ingen `/`, `\` eller `..`, så navnet aldri kan peke ut av mappen i arkivet.
pub fn valid_file_name(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else { return false };
    let chars = stem.chars().count();
    (1..=MAX_STEM_CHARS).contains(&chars)
        && stem.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        && FILE_TYPES.contains(&extension)
}

/// En fil i programmet. Bare navnet skrives til `document.json`; teksten hører til arkivet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct PythonFile {
    pub name: String,
    pub text: String,
}

impl From<String> for PythonFile {
    fn from(name: String) -> Self {
        PythonFile { name, text: String::new() }
    }
}

impl From<PythonFile> for String {
    fn from(file: PythonFile) -> Self {
        file.name
    }
}

/// Filene i dokumentets Python-program, i den rekkefølgen eleven har dem.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PythonProgram {
    #[serde(deserialize_with = "limits::python_files")]
    pub files: Vec<PythonFile>,
    #[serde(flatten)]
    pub unknown: UnknownFields,
}

impl PythonProgram {
    /// Sjekk navn, antall og størrelse. Det samme gjelder ved lagring, åpning og redigering.
    pub fn validate(&self) -> Result<(), DocError> {
        limits::check_python(self)
    }

    /// Navnet arkivoppføringen har.
    pub(crate) fn entry_name(name: &str) -> String {
        format!("{ENTRY_PREFIX}{name}")
    }

    pub(crate) fn invalid_name(name: &str) -> DocError {
        DocError::Invalid(msg!("file.pythonBadName", name = name))
    }
}
