//! Filene i appens datamappe: skrives atomisk, og en fil som ikke kan leses, flyttes til side
//! og meldes fra om i stedet for å bli overskrevet.

use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use skolecas_doc::FormatVersion;

use crate::{Host, Session};

/// Større enn dette blir ingen av filene appen selv skriver.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Hva som er galt med en fil.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    /// Filen var uleselig og er flyttet til side.
    #[default]
    Damaged,
    /// Noe kunne ikke leses; hele filen er kopiert.
    Partial,
    /// Filen kunne ikke flyttes og blir ikke overskrevet.
    Locked,
    /// Dokumentet kommer fra en nyere versjon.
    NewerFormat,
}

/// Noe brukeren bør få vite om filene. Grensesnittet setter sammen teksten.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppNotice {
    pub kind: NoticeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Navnet på den skadede kopien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<String>,
    /// Filformatet til et dokument fra en nyere versjon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Det økten vet om datamappen.
#[derive(Debug, Default)]
pub(crate) struct AppData {
    notices: Vec<AppNotice>,
    /// Uleselige filer som ikke lot seg flytte, så lenge de ligger der.
    locked: RefCell<BTreeSet<String>>,
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

fn read_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, msg!("file.tooBig")));
    }
    Ok(bytes)
}

/// Skriv en fil i datamappen. Mappen opprettes ved behov.
pub(crate) fn store(dir: &Path, file: &str, data: &[u8]) -> Result<(), Message> {
    fs::create_dir_all(dir).map_err(Reason::reason)?;
    write(&dir.join(file), data)
}

/// Skriv en fil slik at en eksisterende enten blir helt erstattet eller stående urørt.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<(), Message> {
    skolecas_doc::write_atomic(path, data).map_err(Reason::reason)
}

impl AppData {
    /// Innholdet i en JSON-fil. `None` når den ikke finnes, eller ikke kan leses; da flyttes den
    /// til side.
    pub(crate) fn read<T: DeserializeOwned>(&mut self, dir: &Path, file: &str) -> Option<T> {
        let found = match read_bytes(&dir.join(file)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(_) => None,
            Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        };
        if found.is_none() {
            self.set_aside(dir, file);
        }
        found
    }

    /// Flytt en uleselig fil til side.
    pub(crate) fn set_aside(&mut self, dir: &Path, file: &str) {
        let (kind, moved_to) = match skolecas_doc::set_aside(&dir.join(file)) {
            Ok(to) => (NoticeKind::Damaged, file_name(&to)),
            Err(_) => {
                self.locked.get_mut().insert(file.to_owned());
                (NoticeKind::Locked, None)
            }
        };
        self.notices.push(AppNotice { kind, file: Some(file.to_owned()), moved_to, version: None });
    }

    /// Noe i fila kunne ikke leses: flytt originalen til side og skriv `kept`, det som kunne
    /// leses, på plassen. Neste oppstart har da ingenting å melde.
    pub(crate) fn keep_copy<T: Serialize>(&mut self, dir: &Path, file: &str, kept: &T) {
        let path = dir.join(file);
        let (kind, moved_to) = match skolecas_doc::set_aside(&path) {
            Ok(to) => {
                // Går skrivingen galt, ligger alt fortsatt i kopien.
                if let Err(e) = serde_json::to_vec_pretty(kept)
                    .map_err(Reason::reason)
                    .and_then(|json| write(&path, &json))
                {
                    eprintln!("Kunne ikke skrive «{file}»: {e}");
                }
                (NoticeKind::Partial, file_name(&to))
            }
            Err(_) => {
                self.locked.get_mut().insert(file.to_owned());
                (NoticeKind::Locked, None)
            }
        };
        self.notices.push(AppNotice { kind, file: Some(file.to_owned()), moved_to, version: None });
    }

    /// Ligger det en uleselig fil der, som ikke skal overskrives? Er den ryddet bort siden, kan
    /// det skrives igjen.
    pub(crate) fn is_locked(&self, dir: &Path, file: &str) -> bool {
        let mut locked = self.locked.borrow_mut();
        if locked.contains(file)
            && matches!(fs::symlink_metadata(dir.join(file)), Err(e) if e.kind() == io::ErrorKind::NotFound)
        {
            locked.remove(file);
        }
        locked.contains(file)
    }

    /// Skriv en fil i datamappen, men aldri over en uleselig fil som ble stående.
    pub(crate) fn store(&self, dir: &Path, file: &str, data: &[u8]) -> Result<(), Message> {
        if self.is_locked(dir, file) {
            return Err(msg!("file.appDataLocked", file = file));
        }
        store(dir, file, data)
    }

    pub(crate) fn newer_format(&mut self, format: FormatVersion) {
        self.notices.push(AppNotice {
            kind: NoticeKind::NewerFormat,
            version: Some(format.to_string()),
            ..AppNotice::default()
        });
    }
}

impl Session {
    /// Formatet til det åpne dokumentet, når det er nyere enn appens.
    pub(crate) fn newer_format(&self) -> Option<FormatVersion> {
        Some(self.frame.format).filter(|f| f.minor_is_newer())
    }
}

impl Host {
    /// Meldingene som venter. Hver gis én gang.
    pub fn take_notices(&mut self) -> Vec<AppNotice> {
        std::mem::take(&mut self.files.notices)
    }

    /// Si fra når det nettopp åpnede dokumentet er fra en nyere versjon.
    pub(crate) fn warn_if_newer(&mut self) {
        if let Some(format) = self.session.newer_format() {
            self.files.newer_format(format);
        }
    }
}
