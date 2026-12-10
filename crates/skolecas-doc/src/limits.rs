//! Hvor store dokumenter som leses. En liten pakket fil kan ellers pakkes ut til gigabyte i
//! minnet. De samme grensene gjelder ved lagring, så alt som kan lagres, kan åpnes igjen.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use skolecas_expr::{Message, msg};

use crate::error::LIST_LIMIT;
use crate::python::PythonProgram;
use crate::{CasRow, DocError, Document, ObjectRecord, Task, ViewportBounds};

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
/// Flest oppgaver i et dokument.
pub const MAX_TASKS: usize = 200;
/// Lengste navn på en oppgave, i tegn.
pub const MAX_TASK_NAME_CHARS: usize = 100;
/// Største Python-program, utpakket (UTF-8).
pub const MAX_PYTHON_FILE_BYTES: u64 = 1 << 20;
/// Lengste felt i toppteksten (kandidatnummer, fag, dato), i tegn.
pub const MAX_HEADER_CHARS: usize = 100;
/// Lengste tekstsvar til én deloppgave, i tegn.
pub const MAX_ANSWER_CHARS: usize = 20_000;
/// Flest svar og figurutsnitt i en oppgave: én per bokstav a–z og ett for radene før første
/// merke, med litt å gå på for nyere versjoner.
const MAX_ANSWERS: usize = 64;

/// Er `key` bokstaven til en deloppgave, a–z? Svarene lagres under den, og utsnittene også
/// (pluss `""` for radene før første merke).
pub fn is_subtask_letter(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_lowercase())
}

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

/// Det som kan sjekkes når hele dokumentet er lest, og før det skrives. Grensene for objekter og
/// rader gjelder per flate i hver oppgave.
pub(crate) fn check_counts(document: &Document) -> Result<(), DocError> {
    at_most(document.tasks.len(), MAX_TASKS, msg!("file.tooManyTasks"))?;
    let header = &document.header;
    for field in [&header.candidate, &header.subject, &header.date] {
        at_most(field.chars().count(), MAX_HEADER_CHARS, msg!("file.headerTooLong"))?;
    }
    for (index, task) in document.tasks.iter().enumerate() {
        check_task(task)?;
        if let Some(program) = &task.python {
            check_python(index, &program.text)?;
        }
    }
    Ok(())
}

fn check_task(task: &Task) -> Result<(), DocError> {
    for surface in [&task.plane, &task.space] {
        at_most(surface.objects.len(), MAX_OBJECTS, msg!("file.tooManyObjects"))?;
        at_most(surface.cas_rows.len(), MAX_CAS_ROWS, msg!("file.tooManyRows"))?;
    }
    at_most(task.spreadsheet.len(), MAX_CELLS, msg!("file.tooManyCells"))?;
    // Et svar under en annen nøkkel kunne verken vises eller slettes. Fila avvises heller enn at
    // teksten forsvinner stille.
    for (key, text) in &task.answers {
        if !is_subtask_letter(key) {
            return Err(DocError::Invalid(msg!("file.answerKeyInvalid", key = key)));
        }
        at_most(text.chars().count(), MAX_ANSWER_CHARS, msg!("file.answerTooLong"))?;
    }
    if let Some(key) = task.figures.keys().find(|k| !k.is_empty() && !is_subtask_letter(k)) {
        return Err(DocError::Invalid(msg!("file.answerKeyInvalid", key = key)));
    }
    Ok(())
}

/// Størrelsen på Python-programmet i oppgave nummer `index` (fra 0).
pub(crate) fn check_python(index: usize, text: &str) -> Result<(), DocError> {
    if text.len() as u64 > MAX_PYTHON_FILE_BYTES {
        return Err(python_too_large(index));
    }
    Ok(())
}

pub(crate) fn python_too_large(index: usize) -> DocError {
    let name = PythonProgram::entry_name(index);
    too_large(msg!("file.entryTooLarge", name = name, max = MAX_PYTHON_FILE_BYTES >> 20))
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

pub(crate) fn tasks<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Task>, D::Error> {
    d.deserialize_seq(Bounded::<Vec<Task>, MAX_TASKS>(PhantomData))
}

pub(crate) fn cells<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    d.deserialize_map(Bounded::<BTreeMap<String, String>, MAX_CELLS>(PhantomData))
}

pub(crate) fn answers<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    d.deserialize_map(Bounded::<BTreeMap<String, String>, MAX_ANSWERS>(PhantomData))
}

/// Utsnittene per bokstav. Et utsnitt som ikke kan leses, som ikke er et ekte område eller som
/// ligger under noe annet enn en bokstav eller `""`, droppes, så figuren tilpasses objektene i
/// stedet.
pub(crate) fn figures<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, ViewportBounds>, D::Error> {
    let raw = d.deserialize_map(Bounded::<BTreeMap<String, serde_json::Value>, MAX_ANSWERS>(
        PhantomData,
    ))?;
    Ok(raw
        .into_iter()
        .filter(|(key, _)| key.is_empty() || is_subtask_letter(key))
        .filter_map(|(key, value)| Some((key, ViewportBounds::deserialize(value).ok()?)))
        .filter(|(_, b)| b.is_area())
        .collect())
}
