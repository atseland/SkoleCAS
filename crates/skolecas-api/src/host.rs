//! Appen rundt dokumentet: filer, nylig brukte, automatisk sikkerhetskopi og gjenoppretting.

use std::path::{Path, PathBuf};

use skolecas_doc::{Document, FILE_EXTENSION, RecentFiles};

use crate::appdata::AppData;
use crate::exam::Exam;
use crate::exam_policy::NO_OPENING;
use crate::{AppSettings, Engines, ErrorDto, RecentDto, Session, deep};

// --- filer ---
const RECENT_FILE: &str = "recent.json";
const AUTOSAVE_FILE: &str = "autosave.skcas";
// --- /filer ---

pub(crate) const DOCUMENT_REPLACED: &str =
    "dokumentet ble byttet mens filvelgeren var framme, så ingenting er gjort";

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
    // --- skall ---
    /// Innholdsnummeret til et dokument som ikke lot seg skrive ut etter en panic.
    pub(crate) suspect: Option<u64>,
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
        let exam = Exam::resume(dir.as_deref(), &mut files);
        // --- dynamics ---
        let perspectives =
            dir.as_deref().map(|d| crate::perspectives::load(d, &mut files)).unwrap_or_default();
        let mut session = Session::with_engines(Engines::symbolic());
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
            suspect: None,
        };
        // --- skall --- etter at eksamen er tatt opp igjen, så fritekst holdes utenfor.
        host.apply_defaults();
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
        if self.autosaved == Some(revision) || self.suspect == Some(revision) {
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
        if accept {
            self.restore(Session::load_document)
        } else if self.recovery.take().is_some() {
            self.discard_autosave()
        } else {
            Ok(())
        }
    }

    /// Last sikkerhetskopien inn i økten med `load`. Den regnes ikke som besvart før det har gått
    /// bra, heller ikke hvis lastingen får panic; ellers ville neste autolagring skrive over den.
    fn restore(
        &mut self,
        load: impl FnOnce(&mut Session, &Document) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        let Some(document) = &self.recovery else { return Ok(()) };
        deep::run(&mut self.session, |session| load(session, document))??;
        self.recovery = None;
        self.document_replaced();
        // Gjenopprettet innhold har ingen fil ennå, så lagring spør hvor.
        self.session.mark_unsaved();
        self.autosaved = Some(self.session.revision());
        self.warn_if_newer();
        Ok(())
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

    // --- skall ---
    /// Brukeren lukker uten å lagre: fjern sikkerhetskopien, og ikke skriv den på nytt for det
    /// samme innholdet.
    pub(crate) fn abandon_changes(&mut self) -> Result<(), String> {
        self.discard_autosave()?;
        self.autosaved = Some(self.session.revision());
        Ok(())
    }

    /// Jobber som hører til det forrige dokumentet, forkastes.
    fn document_replaced(&mut self) {
        self.animation = None;
        self.suspect = None;
    }

    /// Nummeret på dokumentet som er åpent; et annet etter «Ny» og «Åpne».
    pub(crate) fn document(&self) -> u64 {
        self.session.view_state().generation
    }

    /// Avvis arbeid som ble bestilt for et dokument som siden er byttet ut.
    pub(crate) fn same_document(&self, document: u64) -> Result<(), String> {
        if self.document() == document { Ok(()) } else { Err(DOCUMENT_REPLACED.to_owned()) }
    }

    /// Les CSV-tekst inn i dokumentet `document`. Svaret har med det brukeren bør få vite om
    /// innholdet som ble lest inn.
    pub(crate) fn import_csv(
        &mut self,
        at: &str,
        text: &str,
        document: u64,
    ) -> Result<Option<ErrorDto>, String> {
        if self.exam_active() {
            return Err(NO_OPENING.to_owned());
        }
        self.same_document(document)?;
        deep::run(&mut self.session, |session| match session.sheet_import_csv(at, text) {
            Ok(()) => Ok(None),
            Err(notice) if notice.code == "decimalCommaCells" => Ok(Some(notice)),
            Err(error) => Err(error.message),
        })?
    }
    // --- /skall ---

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
        self.document_replaced();
        self.remember(&path);
        self.warn_if_newer();
        self.discard_autosave()
    }

    pub fn new_document(&mut self) -> Result<(), String> {
        self.session.new_document();
        self.document_replaced();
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Mutex;

    use super::*;
    use crate::rpc::{self, ENGINE_PANIC};

    // Lastingen går på en egen tråd; en panic der skal nå vernet, og kopien skal bli liggende.
    #[test]
    fn a_panic_while_restoring_keeps_the_backup() {
        let dir = std::env::temp_dir().join(format!("skolecas-restore-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut first = Host::new(Some(dir.clone()));
        first.session.eval_input("a = 1");
        first.autosave().unwrap();
        let host = Mutex::new(Host::new(Some(dir.clone())));
        let result = rpc::guarded(&host, |h| h.restore(|_, _| panic!("testpanikk")));
        assert_eq!(result.unwrap_err(), ENGINE_PANIC);
        assert!(!host.is_poisoned());
        let mut host = rpc::lock(&host);
        assert!(host.recoverable().is_some(), "sikkerhetskopien regnes ikke som besvart");
        host.recover(true).unwrap();
        assert_eq!(host.session.objects().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
