//! Filkommandoene: de som kan vise en filvelger. Hver står én gang i tabellen her, med hva den
//! gjør med filen og hvem som utfører den. Listen skallet og grensesnittet ruter etter
//! ([`FILE_COMMANDS`]) og eksamensreglene (se [`crate::exam_policy`]) leses derfra.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::{Message, msg};

use crate::Host;
use crate::exam_policy::Access::{self, Reads, Writes};
use crate::rpc::{FileChooser, lock};
use crate::wire::{arguments, reply};
use crate::{animate, custom_tools, export, python, sheet};

type Run = fn(&Mutex<Host>, &str, Value, &dyn FileChooser) -> Result<Value, Message>;

struct FileSpec {
    name: &'static str,
    access: Access,
    run: Run,
}

const fn file(name: &'static str, access: Access, run: Run) -> FileSpec {
    FileSpec { name, access, run }
}

const FILES: [FileSpec; 16] = [
    file("anim_save", Writes, |host, _, _, chooser| animate::save(host, chooser)),
    file("customtool_export", Writes, custom_tools::export_file),
    file("customtool_import", Reads, custom_tools::import_file),
    file("save", Writes, save),
    file("open", Reads, open),
    file("export_svg", Writes, export::call_file),
    file("export_png", Writes, export::call_file),
    file("export_markdown", Writes, export::call_file),
    file("export_csv", Writes, export::call_file),
    file("exam_save_log", Writes, export::call_file),
    file("export_protocol", Writes, export::call_file),
    file("sheet_import_csv", Reads, sheet::files::import_file),
    file("sheet_export_csv", Writes, sheet::files::export_file),
    file("python_open_file", Reads, python::open_file),
    file("python_export_file", Writes, python::export_file),
    file("python_save_bytes", Writes, python::save_bytes),
];

/// Kommandoene som kan vise en filvelger og derfor må kjøres med [`crate::rpc::call_file`].
pub const FILE_COMMANDS: [&str; FILES.len()] = {
    let mut names = [""; FILES.len()];
    let mut at = 0;
    while at < FILES.len() {
        names[at] = FILES[at].name;
        at += 1;
    }
    names
};

fn find(command: &str) -> Option<&'static FileSpec> {
    FILES.iter().find(|f| f.name == command)
}

/// Hva filkommandoen gjør med filen, `None` for en som ikke står i tabellen.
pub(crate) fn access(command: &str) -> Option<Access> {
    find(command).map(|f| f.access)
}

/// Utfør en filkommando.
pub(crate) fn run(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let spec = find(command).ok_or_else(|| msg!("rpc.unknownFileCommand", name = command))?;
    (spec.run)(host, command, args, chooser)
}

/// Svaret på en filkommando.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Done {
    /// `false` når brukeren avbrøt filvelgeren.
    pub done: bool,
}

pub(crate) fn done(done: bool) -> Result<Value, Message> {
    reply(Done { done })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Save {
    /// «Lagre som»: spør om filen selv om dokumentet har en.
    save_as: bool,
}

fn save(
    host: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: Save = arguments(args)?;
    let (known, suggested, document) = {
        let host = lock(host);
        let known = host.path().map(PathBuf::from);
        (known, host.suggested_file_name(), host.whole_document())
    };
    let path = match known.filter(|_| !a.save_as) {
        Some(path) => path,
        None => match chooser.save_path(&suggested) {
            Some(path) => path,
            None => return done(false),
        },
    };
    let mut host = lock(host);
    host.same_whole_document(document)?;
    host.save_to(path)?;
    done(true)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Open {
    /// En fil fra listen over nylig brukte; uten den vises filvelgeren.
    path: Option<String>,
}

fn open(
    host: &Mutex<Host>,
    _: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    let a: Open = arguments(args)?;
    let path = match a.path {
        Some(path) => lock(host).recent_path(&path).ok_or_else(|| msg!("file.notRecent"))?,
        None => match chooser.open_path() {
            Some(path) => path,
            None => return done(false),
        },
    };
    lock(host).open(path)?;
    done(true)
}
