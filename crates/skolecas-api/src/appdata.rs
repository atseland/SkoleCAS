//! Filene i appens datamappe: skrives atomisk, og en fil som ikke kan leses, flyttes til side
//! og meldes fra om i stedet for å bli overskrevet.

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

/// Noe brukeren bør få vite om filene. Grensesnittet setter sammen teksten.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppNotice {
    /// `damaged` (flyttet til side), `partial` (noe kunne ikke leses; hele fila er kopiert),
    /// `locked` (kunne ikke flyttes og blir ikke overskrevet) eller `newerFormat`.
    pub kind: &'static str,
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
    /// Uleselige filer som ikke lot seg flytte.
    locked: BTreeSet<String>,
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

fn read_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "fila er for stor"));
    }
    Ok(bytes)
}

/// Skriv en fil i datamappen. Mappen opprettes ved behov.
pub(crate) fn store(dir: &Path, file: &str, data: &[u8]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    write(&dir.join(file), data)
}

/// Skriv en fil slik at en eksisterende enten blir helt erstattet eller stående urørt.
pub(crate) fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    skolecas_doc::write_atomic(path, data).map_err(|e| e.to_string())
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
            Ok(to) => ("damaged", file_name(&to)),
            Err(_) => {
                self.locked.insert(file.to_owned());
                ("locked", None)
            }
        };
        self.notices.push(AppNotice { kind, file: Some(file.to_owned()), moved_to, version: None });
    }

    /// Noe i fila kunne ikke leses og blir borte ved neste skriving: ta vare på en kopi.
    pub(crate) fn keep_copy(&mut self, dir: &Path, file: &str) {
        let path = dir.join(file);
        let Ok(bytes) = read_bytes(&path) else { return };
        // Flyttes originalen til side, kan en kopi skrives tilbake på plassen.
        match skolecas_doc::set_aside(&path) {
            Ok(to) => {
                if write(&path, &bytes).is_err() {
                    self.locked.insert(file.to_owned());
                }
                self.notices.push(AppNotice {
                    kind: "partial",
                    file: Some(file.to_owned()),
                    moved_to: file_name(&to),
                    version: None,
                });
            }
            Err(_) => {
                self.locked.insert(file.to_owned());
                self.notices.push(AppNotice {
                    kind: "locked",
                    file: Some(file.to_owned()),
                    ..AppNotice::default()
                });
            }
        }
    }

    pub(crate) fn is_locked(&self, file: &str) -> bool {
        self.locked.contains(file)
    }

    /// Skriv en fil i datamappen, men aldri over en uleselig fil som ble stående.
    pub(crate) fn store(&self, dir: &Path, file: &str, data: &[u8]) -> Result<(), String> {
        if self.is_locked(file) {
            return Err(format!(
                "«{file}» i datamappen kunne ikke leses eller flyttes, så den overskrives ikke"
            ));
        }
        store(dir, file, data)
    }

    pub(crate) fn newer_format(&mut self, format: FormatVersion) {
        self.notices.push(AppNotice {
            kind: "newerFormat",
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
