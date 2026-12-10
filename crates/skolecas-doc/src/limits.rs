//! Hvor store dokumenter som leses. En liten pakket fil kan ellers pakkes ut til gigabyte i
//! minnet. De samme grensene gjelder ved lagring, så alt som kan lagres, kan åpnes igjen.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use skolecas_expr::{Message, msg};

use crate::error::LIST_LIMIT;
use crate::python::{PythonFile, PythonProgram, valid_file_name};
use crate::{CasRow, DocError, Document, ObjectRecord};

/// Største `.skcas`-fil, pakket.
pub const MAX_FILE_BYTES: u64 = 40 * 1024 * 1024;
/// Største `document.json`, utpakket.
pub const MAX_DOCUMENT_BYTES: u64 = 32 * 1024 * 1024;
/// Flest verdier i `document.json`. Hver koster langt mer i minnet enn i teksten.
const MAX_VALUES: usize = 2_500_000;
pub const MAX_OBJECTS: usize = 100_000;
pub const MAX_CAS_ROWS: usize = 10_000;
/// Flest celler med innhold i regnearket.
pub const MAX_CELLS: usize = 500_000;
/// Flest filer i Python-programmet, med hovedprogrammet.
pub const MAX_PYTHON_FILES: usize = 20;
/// Største Python-fil, utpakket (UTF-8).
pub const MAX_PYTHON_FILE_BYTES: u64 = 1 << 20;

fn too_large(what: Message) -> DocError {
    DocError::TooLarge(what)
}

fn at_most(count: usize, max: usize, what: Message) -> Result<(), DocError> {
    if count > max {
        return Err(too_large(what.with("count", count).with("max", max)));
    }
    Ok(())
}

/// Tell omtrent hvor mange verdier JSON-teksten har, uten å bygge dem: hver `{`, `[` og hvert
/// komma utenfor tekststrenger begynner høyst én.
fn values(json: &[u8]) -> usize {
    let (mut count, mut quoted, mut escaped) = (0, false, false);
    for byte in json {
        if quoted {
            quoted = escaped || *byte != b'"';
            escaped = !escaped && *byte == b'\\';
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' | b',' => count += 1,
                _ => {}
            }
        }
    }
    count
}

/// Er teksten liten nok til å tolkes?
pub(crate) fn check_json(json: &[u8]) -> Result<(), DocError> {
    if json.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(too_large(msg!("file.contentTooLarge", max = MAX_DOCUMENT_BYTES >> 20)));
    }
    at_most(values(json), MAX_VALUES, msg!("file.tooManyValues"))
}

/// Antallene som kan sjekkes før dokumentet skrives. Grensene for objekter og rader gjelder per
/// flate.
pub(crate) fn check_counts(document: &Document) -> Result<(), DocError> {
    for surface in [&document.plane, &document.space] {
        at_most(surface.objects.len(), MAX_OBJECTS, msg!("file.tooManyObjects"))?;
        at_most(surface.cas_rows.len(), MAX_CAS_ROWS, msg!("file.tooManyRows"))?;
    }
    at_most(document.spreadsheet.len(), MAX_CELLS, msg!("file.tooManyCells"))?;
    document.python.as_ref().map_or(Ok(()), PythonProgram::validate)
}

/// Navn, antall og størrelse på filene i Python-programmet.
pub(crate) fn check_python(program: &PythonProgram) -> Result<(), DocError> {
    at_most(program.files.len(), MAX_PYTHON_FILES, msg!("file.tooManyPythonFiles"))?;
    for (n, file) in program.files.iter().enumerate() {
        if !valid_file_name(&file.name) {
            return Err(PythonProgram::invalid_name(&file.name));
        }
        if program.files[..n].iter().any(|f| f.name.to_lowercase() == file.name.to_lowercase()) {
            return Err(DocError::Invalid(msg!("file.pythonDuplicate", name = &file.name)));
        }
        if file.text.len() as u64 > MAX_PYTHON_FILE_BYTES {
            let name = PythonProgram::entry_name(&file.name);
            return Err(too_large(msg!(
                "file.entryTooLarge",
                name = name,
                max = MAX_PYTHON_FILE_BYTES >> 20
            )));
        }
    }
    Ok(())
}

/// En liste som avvises mens den leses, før den har fått vokse.
struct Bounded<T, const MAX: usize>(PhantomData<T>);

fn refuse<E: Error>(max: usize) -> E {
    E::custom(format!("{LIST_LIMIT}{max}"))
}

impl<'de, T: Deserialize<'de>, const MAX: usize> Visitor<'de> for Bounded<Vec<T>, MAX> {
    type Value = Vec<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut out = Vec::new();
        while let Some(item) = seq.next_element()? {
            if out.len() == MAX {
                return Err(refuse(MAX));
            }
            out.push(item);
        }
        Ok(out)
    }
}

impl<'de, T: Deserialize<'de>, const MAX: usize> Visitor<'de>
    for Bounded<BTreeMap<String, T>, MAX>
{
    type Value = BTreeMap<String, T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut out = BTreeMap::new();
        while let Some((key, value)) = map.next_entry()? {
            if out.len() == MAX {
                return Err(refuse(MAX));
            }
            out.insert(key, value);
        }
        Ok(out)
    }
}

pub(crate) fn objects<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ObjectRecord>, D::Error> {
    d.deserialize_seq(Bounded::<Vec<ObjectRecord>, MAX_OBJECTS>(PhantomData))
}

pub(crate) fn cas_rows<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<CasRow>, D::Error> {
    d.deserialize_seq(Bounded::<Vec<CasRow>, MAX_CAS_ROWS>(PhantomData))
}

pub(crate) fn python_files<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PythonFile>, D::Error> {
    d.deserialize_seq(Bounded::<Vec<PythonFile>, MAX_PYTHON_FILES>(PhantomData))
}

pub(crate) fn cells<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    d.deserialize_map(Bounded::<BTreeMap<String, String>, MAX_CELLS>(PhantomData))
}
