//! Appen rundt dokumentet: filer, nylig brukte, automatisk sikkerhetskopi og gjenoppretting.

use std::path::{Path, PathBuf};

use skolecas_doc::{Document, FILE_EXTENSION, RecentFiles};

use crate::appdata::AppData;
use crate::exam::Exam;
use crate::{AppSettings, Engines, RecentDto, Session, deep};

// --- filer ---
const RECENT_FILE: &str = "recent.json";
const AUTOSAVE_FILE: &str = "autosave.skcas";
// --- /filer ---

pub(crate) const NO_OPENING: &str = "filer kan ikke åpnes i eksamensmodus";

/// En økt med appens datamappe. Uten datamappe huskes ingenting mellom kjøringene.
pub struct Host {
    pub session: Session,
    pub(crate) dir: Option<PathBuf>,
    recent: RecentFiles,
    /// Sikkerhetskopien fra forrige kjøring, til brukeren har tatt stilling til den.
    pub(crate) recovery: Option<Document>,
    /// Innholdsnummeret i den siste sikkerhetskopien.
    autosaved: Option<u64>,
    /// Navnet på et dokument som aldri er lagret, på brukerens språk.
    pub untitled: String,
    // --- settings/export/exam ---
    pub(crate) app: AppSettings,
    pub(crate) exam: Exam,
    // --- /settings/export/exam ---
    // --- dynamics ---
    /// Perspektivene som er lagret for alle dokumenter.
    pub(crate) perspectives: Vec<crate::Perspective>,
    // --- custom tools ---
    /// Appens verktøybibliotek.
    pub(crate) library: crate::custom_tools::Shelf,
    // --- animation export ---
    /// Eksporten som pågår.
    pub(crate) animation: Option<crate::animate::Animation>,
    // --- filer ---
    /// Datamappens uleselige filer og meldingene til brukeren.
    pub(crate) files: AppData,
}

impl Host {
    pub fn new(dir: Option<PathBuf>) -> Self {
        // --- filer ---
        let mut files = AppData::default();
        let recent = dir.as_deref().map(|dir| {
            skolecas_doc::remove_stale_temp_files(dir);
            // Leses først for å oppdage en skadet liste.
            let _ = files.read::<RecentFiles>(dir, RECENT_FILE);
            RecentFiles::load(dir)
        });
        let recent = recent.unwrap_or_default();
        let recovery = dir.as_deref().and_then(|dir| match skolecas_doc::recover_autosave(dir) {
            Ok(found) => found,
            Err(_) => {
                // En skadet kopi flyttes til side, så den ikke overskrives og ikke meldes igjen.
                files.set_aside(dir, AUTOSAVE_FILE);
                None
            }
        });
        // --- /filer ---
        // --- settings/export/exam ---
        let app = dir.as_deref().map(|d| AppSettings::load(d, &mut files)).unwrap_or_default();
        let exam = Exam::resume(dir.as_deref());
        // --- dynamics ---
        let perspectives =
            dir.as_deref().map(|d| crate::perspectives::load(d, &mut files)).unwrap_or_default();
        let mut session = Session::with_engines(Engines::symbolic());
        session.set_defaults(app.defaults.clone());
        // --- ytelse ---
        session.set_defer_policy(Some(skolecas_geo::DeferPolicy::default()));
        // --- /ytelse ---
        // --- /settings/export/exam ---
        // --- custom tools ---
        let library = dir
            .as_deref()
            .map(|d| crate::custom_tools::load_library(d, &mut files))
            .unwrap_or_default();
        let mut host = Host {
            session,
            dir,
            recent,
            recovery,
            autosaved: None,
            untitled: "Uten navn".to_owned(),
            app,
            exam,
            perspectives,
            library,
            animation: None,
            files,
        };
        host.sync_library();
        host
    }

    /// Vindustittelen, med merke for ulagrede endringer.
    pub fn title(&self) -> String {
        let state = self.session.document_state();
        let name = state.name.unwrap_or_else(|| self.untitled.clone());
        let mark = if state.dirty { " •" } else { "" };
        format!("{name}{mark} – SkoleCAS")
    }

    /// Oppdater sikkerhetskopien: skriv ulagrede endringer, fjern den når alt er lagret.
    pub fn autosave(&mut self) -> Result<(), String> {
        let Some(dir) = &self.dir else { return Ok(()) };
        // En kopi brukeren ikke har tatt stilling til, skal ikke overskrives.
        if self.recovery.is_some() {
            return Ok(());
        }
        // --- filer ---
        if self.files.is_locked(AUTOSAVE_FILE) {
            return Err("den gamle sikkerhetskopien er uleselig og overskrives ikke".to_owned());
        }
        if !self.session.dirty() {
            if self.autosaved.take().is_some() {
                skolecas_doc::discard_autosave(dir).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let revision = self.session.revision();
        if self.autosaved == Some(revision) {
            return Ok(());
        }
        deep::run(&mut self.session, |session| {
            let document = session.to_document()?;
            skolecas_doc::write_autosave(&document, dir).map_err(|e| e.to_string())
        })??;
        self.autosaved = Some(revision);
        Ok(())
    }

    /// Navnet på dokumentet som kan gjenopprettes.
    pub fn recoverable(&self) -> Option<String> {
        self.recovery.as_ref().map(|d| {
            Some(d.metadata.title.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| self.untitled.clone())
        })
    }

    /// Gjenopprett sikkerhetskopien (`accept`) eller forkast den.
    pub fn recover(&mut self, accept: bool) -> Result<(), String> {
        let Some(document) = self.recovery.take() else { return Ok(()) };
        if accept {
            let loaded = deep::run(&mut self.session, |session| session.load_document(&document));
            if let Err(e) = loaded.and_then(|r| r) {
                self.recovery = Some(document);
                return Err(e);
            }
            // Gjenopprettet innhold har ingen fil ennå, så lagring spør hvor.
            self.session.mark_unsaved();
            self.autosaved = Some(self.session.revision());
            self.warn_if_newer();
            Ok(())
        } else {
            self.discard_autosave()
        }
    }

    /// Fjern sikkerhetskopien, f.eks. når brukeren lukker uten å lagre. En kopi fra forrige
    /// kjøring som brukeren ikke har tatt stilling til, blir liggende; bare [`Host::recover`]
    /// avgjør den.
    pub fn discard_autosave(&mut self) -> Result<(), String> {
        self.autosaved = None;
        if self.recovery.is_some() || self.files.is_locked(AUTOSAVE_FILE) {
            return Ok(());
        }
        match &self.dir {
            Some(dir) => skolecas_doc::discard_autosave(dir).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    fn remember(&mut self, path: &Path) {
        self.recent.add(path);
        if let Some(dir) = &self.dir
            && !self.files.is_locked(RECENT_FILE)
        {
            // Listen er en bekvemmelighet; at den ikke kan skrives, stopper ingenting.
            let _ = self.recent.save(dir);
        }
    }

    /// Navnet «Lagre som» foreslår.
    pub fn suggested_file_name(&self) -> String {
        let name = self.session.document_state().name.unwrap_or_else(|| self.untitled.clone());
        format!("{name}.{FILE_EXTENSION}")
    }

    /// Lagre til en fil brukeren har valgt.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        deep::run(&mut self.session, |session| session.save_to(path.clone()))??;
        self.remember(&path);
        self.discard_autosave()
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        if self.exam_active() {
            return Err(NO_OPENING.to_owned());
        }
        let opened = deep::run(&mut self.session, |session| session.open(path.clone()));
        if let Err(e) = opened.and_then(|r| r) {
            if !path.exists() {
                self.recent.remove(&path);
            }
            return Err(e);
        }
        self.remember(&path);
        self.warn_if_newer();
        self.discard_autosave()
    }

    pub fn new_document(&mut self) -> Result<(), String> {
        self.session.new_document();
        self.discard_autosave()
    }

    pub fn recent_files(&self) -> Vec<RecentDto> {
        if self.exam_active() {
            return Vec::new();
        }
        self.recent
            .files()
            .iter()
            .map(|p| RecentDto {
                path: p.to_string_lossy().into_owned(),
                name: p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
            })
            .collect()
    }

    /// Stien i listen over nylig brukte som svarer til teksten.
    pub fn recent_path(&self, path: &str) -> Option<PathBuf> {
        self.recent.files().iter().find(|p| p.to_string_lossy() == path).cloned()
    }
}
