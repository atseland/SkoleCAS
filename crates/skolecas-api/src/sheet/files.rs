//! CSV-filer inn og ut av regnearket.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use skolecas_expr::{Message, msg};

use super::Cell;
use crate::files::done;
use crate::rpc::{FileChooser, lock};
use crate::wire::{arguments, reply};
use crate::{ErrorDto, Host, deep};

/// Svaret på en CSV-import.
#[derive(Debug, Clone, Serialize)]
pub struct CsvImport {
    /// `false` når brukeren avbrøt filvelgeren.
    pub done: bool,
    /// Det brukeren bør få vite om innholdet som ble lest inn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<ErrorDto>,
}

/// Største CSV-fil som leses.
const MAX_CSV_BYTES: u64 = 4 * 1024 * 1024;

impl Host {
    /// Les CSV-tekst inn i dokumentet `document`. Svaret har med det brukeren bør få vite om
    /// innholdet som ble lest inn.
    pub(crate) fn import_csv(
        &mut self,
        at: &str,
        text: &str,
        document: u64,
    ) -> Result<Option<ErrorDto>, Message> {
        self.require_reading()?;
        self.same_document(document)?;
        // Regnearket hører til planet, også når 3D er valgt.
        deep::run(&mut self.session, |session| {
            match session.on_plane(|plane| plane.sheet_import_csv(at, text)) {
                Ok(()) => Ok(None),
                Err(notice) if notice.code == "decimalCommaCells" => Ok(Some(notice)),
                Err(error) => Err(error.into()),
            }
        })?
    }
}

/// Tekst fra en CSV-fil. Filer som ikke er UTF-8 leses som Latin-1, som eldre regneark bruker.
fn read_csv(path: &Path) -> Result<String, Message> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_CSV_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| {
            msg!("file.csvRead", path = path.display().to_string(), reason = e.to_string())
        })?;
    if bytes.len() as u64 > MAX_CSV_BYTES {
        return Err(msg!("sheet.csvTooLarge"));
    }
    Ok(String::from_utf8(bytes)
        .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
}

pub(crate) fn import_file(
    host: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: Cell = arguments(args)?;
    let document = lock(host).document();
    let Some(path) = chooser.open_csv_path() else { return done(false) };
    let text = read_csv(&path)?;
    let notice = lock(host).import_csv(&a.cell, &text, document)?;
    reply(CsvImport { done: true, notice })
}

pub(crate) fn export_file(
    host: &Mutex<Host>,
    _: &str,
    _: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let (suggested, document) = {
        let host = lock(host);
        let name = host.session.document_state().name;
        let name = name.unwrap_or_else(|| host.untitled());
        (format!("{name}.csv"), host.document())
    };
    let Some(path): Option<PathBuf> = chooser.save_csv_path(&suggested) else {
        return done(false);
    };
    // Merket først i filen gjør at regneark leser den som UTF-8.
    let text = {
        let mut host = lock(host);
        host.same_document(document)?;
        format!("\u{feff}{}", host.session.on_plane(|plane| plane.sheet_csv()))
    };
    crate::appdata::write(&path, text.as_bytes())?;
    done(true)
}
