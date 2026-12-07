//! Python-delappen: filene i dokumentet og filene eleven henter fra og skriver til maskinen.
//! Kjøringen selv skjer i grensesnittet (Pyodide); her ligger bare det som lagres.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::{
    MAX_PYTHON_FILE_BYTES, PYTHON_MAIN, PythonFile, PythonProgram, valid_python_file_name,
};
use skolecas_expr::{Message, msg};

use crate::errors::Reason;
use crate::files::done;
use crate::python_graphics::PythonSeries;
use crate::rpc::FileChooser;
use crate::wire::{arguments, reply};
use crate::{Host, Session, base64};

/// Største fil `python_save_bytes` skriver, f.eks. et bilde.
const MAX_SAVED_BYTES: usize = 32 << 20;
/// Lengste filnavn en eksport kan foreslå, i tegn.
const MAX_SAVED_NAME: usize = 100;

/// En fil i programmet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PythonFileDto {
    pub name: String,
    pub text: String,
}

/// Filene i dokumentets Python-program. Tom liste når dokumentet ikke har Python.
#[derive(Debug, Clone, Serialize)]
pub struct PythonFiles {
    pub files: Vec<PythonFileDto>,
}

/// Svaret på `python_open_file`.
#[derive(Debug, Clone, Serialize)]
pub struct PythonOpened {
    /// `true` når brukeren avbrøt filvelgeren; da er `name` og `text` tomme.
    pub cancelled: bool,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Purpose {
    /// Et program som erstatter hovedprogrammet; navnet er bare til informasjon.
    Program,
    /// En datafil eller modul ved siden av programmet; navnet må kunne brukes i dokumentet.
    Data,
}

#[derive(Deserialize)]
struct Open {
    purpose: Purpose,
}

#[derive(Deserialize)]
struct SetFiles {
    files: Vec<PythonFileDto>,
}

#[derive(Deserialize)]
struct Export {
    name: String,
    text: String,
}

#[derive(Deserialize)]
struct SaveBytes {
    name: String,
    base64: String,
}

impl Session {
    pub fn python_files(&self) -> PythonFiles {
        let files = self.frame.python.iter().flat_map(|p| &p.files);
        PythonFiles {
            files: files
                .map(|f| PythonFileDto { name: f.name.clone(), text: f.text.clone() })
                .collect(),
        }
    }

    /// Erstatt filene. Et program uten innhold er det samme som ingen Python, så å åpne delappen
    /// gjør ikke dokumentet ulagret. Ved feil endres ingenting.
    pub fn python_set_files(&mut self, files: Vec<PythonFileDto>) -> Result<(), Message> {
        let blank = files.iter().all(|f| f.name == PYTHON_MAIN && f.text.is_empty());
        let mut next = (!blank).then(|| PythonProgram {
            files: files.into_iter().map(|f| PythonFile { name: f.name, text: f.text }).collect(),
            // Felt fra nyere versjoner står igjen.
            unknown: self.frame.python.as_ref().map(|p| p.unknown.clone()).unwrap_or_default(),
        });
        if let Some(program) = &next {
            program.validate().map_err(Reason::reason)?;
        } else if let Some(old) = &self.frame.python
            && !old.unknown.is_empty()
        {
            next = Some(PythonProgram { files: Vec::new(), unknown: old.unknown.clone() });
        }
        if next != self.frame.python {
            self.frame.python = next;
            self.frame_revision += 1;
        }
        Ok(())
    }
}

pub(crate) fn handles(command: &str) -> bool {
    matches!(command, "python_files" | "python_set_files" | "python_to_graphics")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "python_files" => reply(host.session.python_files()),
        "python_set_files" => {
            host.session.python_set_files(arguments::<SetFiles>(args)?.files)?;
            reply(serde_json::Map::new())
        }
        "python_to_graphics" => {
            reply(host.session.python_to_graphics(arguments::<PythonSeries>(args)?)?)
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn too_large(name: &str) -> Message {
    msg!("file.entryTooLarge", name = name, max = MAX_PYTHON_FILE_BYTES >> 20)
}

/// Teksten i en fil, som UTF-8 uten byte-order-merke.
fn read_text(path: &Path, name: &str) -> Result<String, Message> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_PYTHON_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(Reason::reason)?;
    if bytes.len() as u64 > MAX_PYTHON_FILE_BYTES {
        return Err(too_large(name));
    }
    let text = String::from_utf8(bytes).map_err(|_| msg!("file.pythonNotText", name = name))?;
    Ok(text.trim_start_matches('\u{feff}').to_owned())
}

pub(crate) fn open_file(
    _: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: Open = arguments(args)?;
    let Some(path) = chooser.open_python_path() else {
        return reply(PythonOpened { cancelled: true, name: String::new(), text: String::new() });
    };
    let name = file_name(&path);
    if a.purpose == Purpose::Data && !valid_python_file_name(&name) {
        return Err(msg!("file.pythonBadName", name = name));
    }
    let text = read_text(&path, &name)?;
    reply(PythonOpened { cancelled: false, name, text })
}

/// Et filnavn som er trygt å foreslå i en lagredialog: ett navn, ingen mappe.
fn safe_name(name: &str) -> bool {
    let plain = !name.is_empty()
        && name.chars().count() <= MAX_SAVED_NAME
        && !name.starts_with('.')
        && !name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'));
    plain && Path::new(name).file_name().is_some_and(|n| n == name)
}

pub(crate) fn export_file(
    _: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: Export = arguments(args)?;
    if !valid_python_file_name(&a.name) {
        return Err(msg!("file.pythonBadName", name = a.name));
    }
    if a.text.len() as u64 > MAX_PYTHON_FILE_BYTES {
        return Err(too_large(&a.name));
    }
    let Some(path) = chooser.save_python_path(&a.name) else { return done(false) };
    crate::appdata::write(&path, a.text.as_bytes())?;
    done(true)
}

pub(crate) fn save_bytes(
    _: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: SaveBytes = arguments(args)?;
    if !safe_name(&a.name) {
        return Err(msg!("file.pythonBadName", name = a.name));
    }
    // Fire tegn base64 er tre byte; størrelsen sjekkes før noe pakkes ut.
    if a.base64.len() / 4 * 3 > MAX_SAVED_BYTES {
        return Err(msg!("file.contentTooLarge", max = MAX_SAVED_BYTES >> 20));
    }
    let bytes = base64::decode(&a.base64).ok_or_else(|| msg!("export.badBase64"))?;
    let Some(path) = chooser.save_python_path(&a.name) else { return done(false) };
    crate::appdata::write(&path, &bytes)?;
    done(true)
}
