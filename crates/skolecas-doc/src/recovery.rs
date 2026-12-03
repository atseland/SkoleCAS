//! Autolagring, gjenoppretting og listen over nylig brukte filer.

use skolecas_expr::msg;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file::write_atomic;
use crate::{DocError, Document, load, save};

/// Så mange filer huskes i listen over nylig brukte.
pub const MAX_RECENT_FILES: usize = 10;

const RECENT_FILE: &str = "recent.json";

fn create_dir(dir: &Path) -> Result<(), DocError> {
    fs::create_dir_all(dir).map_err(|source| DocError::Io { path: dir.to_owned(), source })
}

/// Der den automatiske sikkerhetskopien ligger i appens datamappe.
pub fn autosave_path(app_dir: &Path) -> PathBuf {
    app_dir.join("autosave.skcas")
}

/// Skriv sikkerhetskopien. Mappen opprettes ved behov.
pub fn write_autosave(document: &Document, app_dir: &Path) -> Result<(), DocError> {
    create_dir(app_dir)?;
    save(document, autosave_path(app_dir))
}

/// Sikkerhetskopien fra forrige økt, hvis den finnes. En skadet kopi gir en feil.
pub fn recover_autosave(app_dir: &Path) -> Result<Option<Document>, DocError> {
    match load(autosave_path(app_dir)) {
        Ok(document) => Ok(Some(document)),
        Err(DocError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Flytt en uleselig fil til side som `navn.damaged`, så den hverken går tapt eller overskrives.
/// En eldre skadet kopi blir stående; da heter den nye `navn-2.damaged` og så videre.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    for n in 1..1000 {
        let name = match n {
            1 => format!("{stem}.damaged"),
            _ => format!("{stem}-{n}.damaged"),
        };
        let to = path.with_file_name(name);
        // `symlink_metadata` regner også en lenke uten mål som opptatt.
        if fs::symlink_metadata(&to).is_err() {
            fs::rename(path, &to)?;
            return Ok(to);
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, msg!("file.tooManyDamaged")))
}

/// Fjern sikkerhetskopien, f.eks. etter en vellykket lagring. Greit om den ikke finnes.
pub fn discard_autosave(app_dir: &Path) -> Result<(), DocError> {
    let path = autosave_path(app_dir);
    match fs::remove_file(&path) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => {
            Err(DocError::Io { path, source })
        }
        _ => Ok(()),
    }
}

/// Nylig brukte filer, nyeste først.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentFiles {
    files: Vec<PathBuf>,
}

impl RecentFiles {
    /// Les listen fra `dir`. En manglende eller skadet liste gir en tom liste.
    pub fn load(dir: &Path) -> Self {
        let mut recent: RecentFiles = fs::read(dir.join(RECENT_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        recent.files.truncate(MAX_RECENT_FILES);
        recent
    }

    /// Skriv listen til `dir`. Mappen opprettes ved behov.
    pub fn save(&self, dir: &Path) -> Result<(), DocError> {
        create_dir(dir)?;
        write_atomic(&dir.join(RECENT_FILE), &serde_json::to_vec_pretty(self)?)
    }

    /// Sett filen øverst i listen.
    pub fn add(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        self.remove(&path);
        self.files.insert(0, path);
        self.files.truncate(MAX_RECENT_FILES);
    }

    pub fn remove(&mut self, path: &Path) {
        self.files.retain(|p| p != path);
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }
}
