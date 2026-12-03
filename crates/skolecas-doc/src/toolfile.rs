//! Verktøyfilen `.skverktøy`: en zip-fil med `tools.json` og `README.txt`, til å dele egne
//! verktøy mellom dokumenter og maskiner. Selve verktøyene tolkes ikke her.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::DocError;

/// Filendelsen, uten punktum.
pub const TOOL_EXTENSION: &str = "skverktøy";
/// Største verktøyfil som leses, før og etter utpakking.
pub const MAX_TOOL_BYTES: u64 = 4 * 1024 * 1024;

const ENTRY: &str = "tools.json";
const FORMAT: u32 = 1;

const README: &str = "\
Dette er egendefinerte verktøy fra SkoleCAS, et matematikkprogram for skolen.

Filen er et vanlig zip-arkiv med verktøyene i tools.json.
Velg «Importer» under «Administrer verktøy» i SkoleCAS for å bruke dem.
";

#[derive(Serialize, Deserialize)]
struct Tools {
    format: u32,
    tools: Vec<Value>,
}

/// En zip-fil som bygges en fil om gangen.
pub struct Archive(ZipWriter<Cursor<Vec<u8>>>);

impl Default for Archive {
    fn default() -> Self {
        Archive(ZipWriter::new(Cursor::new(Vec::new())))
    }
}

fn archive_error(error: impl std::fmt::Display) -> DocError {
    DocError::Archive(error.to_string())
}

impl Archive {
    /// Legg til en fil; `compress` utelates for innhold som allerede er pakket, som PNG.
    pub fn add(&mut self, name: &str, data: &[u8], compress: bool) -> Result<(), DocError> {
        let method = if compress { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        let options = SimpleFileOptions::default().compression_method(method);
        self.0.start_file(name, options).map_err(archive_error)?;
        self.0.write_all(data).map_err(archive_error)
    }

    pub fn finish(self) -> Result<Vec<u8>, DocError> {
        Ok(self.0.finish().map_err(archive_error)?.into_inner())
    }
}

/// Pakk verktøyene som innholdet i en verktøyfil.
pub fn tools_to_bytes(tools: &[Value]) -> Result<Vec<u8>, DocError> {
    let mut archive = Archive::default();
    archive.add("README.txt", README.as_bytes(), true)?;
    let json = serde_json::to_vec(&Tools { format: FORMAT, tools: tools.to_vec() })?;
    archive.add(ENTRY, &json, true)?;
    archive.finish()
}

/// Verktøyene i en verktøyfil.
pub fn tools_from_bytes(bytes: &[u8]) -> Result<Vec<Value>, DocError> {
    if bytes.len() as u64 > MAX_TOOL_BYTES {
        return Err(DocError::Invalid("verktøyfilen er for stor".to_owned()));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(archive_error)?;
    let entry = zip.by_name(ENTRY).map_err(archive_error)?;
    let mut json = Vec::new();
    // Størrelsen i filen kan være usann, så lesingen stoppes ved grensen.
    entry.take(MAX_TOOL_BYTES + 1).read_to_end(&mut json).map_err(archive_error)?;
    if json.len() as u64 > MAX_TOOL_BYTES {
        return Err(DocError::Invalid("verktøyfilen er for stor".to_owned()));
    }
    let found: Tools = serde_json::from_slice(&json)?;
    if found.format != FORMAT {
        return Err(DocError::Invalid(
            "verktøyfilen er laget med en annen versjon av SkoleCAS".to_owned(),
        ));
    }
    Ok(found.tools)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tools_round_trip_and_bad_files_are_refused() {
        let tools = vec![json!({ "name": "Passer", "steps": [] })];
        let bytes = tools_to_bytes(&tools).unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert_eq!(tools_from_bytes(&bytes).unwrap(), tools);
        assert!(tools_from_bytes(b"ikke en zip").is_err());
        let mut other = Archive::default();
        other.add("tools.json", br#"{"format":9,"tools":[]}"#, true).unwrap();
        assert!(tools_from_bytes(&other.finish().unwrap()).is_err());
    }
}
