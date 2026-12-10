//! Python-programmet i en oppgave.
//!
//! Hver oppgave har én fil. I `document.json` står bare at oppgaven har et program; teksten ligger
//! i arkivet som en egen oppføring, `python/<nr>/main.py` (oppgavens plass, fra 1), så eleven kan
//! pakke ut filen og finne programmene som vanlige filer.

use serde::{Deserialize, Serialize};

use crate::model::UnknownFields;

/// Navnet programmet har i arkivet og i appen.
pub const MAIN_PROGRAM: &str = "main.py";
/// Filtypene en eksport fra Python-delappen kan ha.
pub const FILE_TYPES: [&str; 6] = ["py", "csv", "txt", "tsv", "json", "dat"];
/// Lengste filnavn før punktumet, i tegn.
pub const MAX_STEM_CHARS: usize = 40;
/// Mappen i arkivet.
const ENTRY_PREFIX: &str = "python/";

/// Er dette et navn en Python-fil kan ha? Bokstaver, sifre, `_`, `-` og mellomrom, så en av
/// filtypene. Ingen `/`, `\` eller `..`, så navnet aldri kan peke ut av en mappe.
pub fn valid_file_name(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else { return false };
    let chars = stem.chars().count();
    (1..=MAX_STEM_CHARS).contains(&chars)
        && stem.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        && FILE_TYPES.contains(&extension)
}

/// Programmet i en oppgave. Teksten hører til arkivet, ikke til `document.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PythonProgram {
    #[serde(skip)]
    pub text: String,
    #[serde(flatten)]
    pub unknown: UnknownFields,
}

impl PythonProgram {
    /// Navnet arkivoppføringen til oppgave nummer `index` (fra 0) har.
    pub(crate) fn entry_name(index: usize) -> String {
        format!("{ENTRY_PREFIX}{}/{MAIN_PROGRAM}", index + 1)
    }
}
