//! Appen rundt dokumentet: filer, nylig brukte, automatisk sikkerhetskopi og gjenoppretting.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::{Path, PathBuf};

use skolecas_doc::{Document, FILE_EXTENSION, Language, RecentFiles};

use crate::appdata::AppData;
use crate::backup::Backup;
use crate::exam::Exam;
use crate::{AppSettings, RecentDto, Session, deep};

const RECENT_FILE: &str = "recent.json";

pub(crate) const DOCUMENT_REPLACED: Message = msg!("file.documentReplaced");

/// En økt med appens datamappe. Uten datamappe huskes ingenting mellom kjøringene.
pub struct Host {
    pub session: Session,
    pub(crate) dir: Option<PathBuf>,
    recent: RecentFiles,
    pub(crate) backup: Backup,
    pub(crate) app: AppSettings,
    pub(crate) exam: Exam,
    /// Perspektivene som er lagret for alle dokumenter.
    pub(crate) perspectives: Vec<crate::Perspective>,
    /// Appens verktøybibliotek.
    pub(crate) library: crate::custom_tools::Shelf,
    /// Eksporten som pågår.
    pub(crate) animation: crate::animate::Exporter,
    /// De tidligere utregningene i kalkulatoren.
    pub(crate) history: crate::calculator::History,
    /// Datamappens uleselige filer og meldingene til brukeren.
    pub(crate) files: AppData,
    /// Innholdsnummeret til et dokument som ikke lot seg skrive ut etter en panic.
    pub(crate) suspect: Option<u64>,
    /// Om `exam_start` tas imot; se [`Host::with_exam`].
    pub(crate) exam_enabled: bool,
}

impl Host {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self::build(dir, crate::contract::EXAM_MODE_ENABLED)
    }

    /// Som [`Host::new`], men med eksamensmodus slått på eller av for denne verten. Appen bruker
    /// `new`, som følger `contract::EXAM_MODE_ENABLED`; testene av eksamenslogikken bruker `true`.
    /// Er den av, avvises `exam_start`, og en eksamen som sto aktiv i datamappen tas ikke opp
    /// igjen (eleven låses ikke inne). Filen `exam.json` røres ikke.
    /// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07), se `docs/eksamensmodus.md`.
    /// Bare for tester (`cfg(test)` eller featuren `exam-testing`), så ingen kaller i appen kan
    /// slå eksamen på utenom `EXAM_MODE_ENABLED`.
    #[cfg(any(test, feature = "exam-testing"))]
    pub fn with_exam(dir: Option<PathBuf>, exam_enabled: bool) -> Self {
        Self::build(dir, exam_enabled)
    }

    fn build(dir: Option<PathBuf>, exam_enabled: bool) -> Self {
        let mut files = AppData::default();
        let recent = dir.as_deref().map(|dir| {
            skolecas_doc::remove_stale_temp_files(dir);
            // Leses først for å oppdage en skadet liste.
            let _ = files.read::<RecentFiles>(dir, RECENT_FILE);
            RecentFiles::load(dir)
        });
        let recent = recent.unwrap_or_default();
        let backup = dir.as_deref().map(|dir| Backup::find(dir, &mut files)).unwrap_or_default();
        let app = dir.as_deref().map(|d| AppSettings::load(d, &mut files)).unwrap_or_default();
        let exam = Exam::resume(dir.as_deref(), &mut files, exam_enabled);
        let perspectives =
            dir.as_deref().map(|d| crate::perspectives::load(d, &mut files)).unwrap_or_default();
        let mut session = Session::new();
        session.set_defer_policy(Some(skolecas_geo::DeferPolicy::default()));
        let library = dir
            .as_deref()
            .map(|d| crate::custom_tools::load_library(d, &mut files))
            .unwrap_or_default();
        let mut host = Host {
            session,
            dir,
            recent,
            backup,
            app,
            exam,
            exam_enabled,
            perspectives,
            library,
            animation: Default::default(),
            history: Default::default(),
            files,
            suspect: None,
        };
        // Etter at eksamen er tatt opp igjen, så fritekst holdes utenfor.
        host.apply_defaults();
        host.sync_library();
        host
    }

    /// Språket brukeren har valgt.
    pub fn language(&self) -> Language {
        self.app.language.unwrap_or_default()
    }

    /// Navnet på et dokument som aldri er lagret, på brukerens språk.
    pub(crate) fn untitled(&self) -> String {
        msg!("word.untitled").in_language(self.language().code())
    }

    /// Vindustittelen, med merke for ulagrede endringer.
    pub fn title(&self) -> String {
        let state = self.session.document_state();
        let name = state.name.unwrap_or_else(|| self.untitled());
        let mark = if state.dirty { " •" } else { "" };
        format!("{name}{mark} – SkoleCAS")
    }

    /// Oppdater sikkerhetskopien: skriv ulagrede endringer, fjern den når alt er lagret.
    pub fn autosave(&mut self) -> Result<(), Message> {
        let Some(dir) = &self.dir else { return Ok(()) };
        self.backup.update(dir, &self.files, &mut self.session, self.suspect)
    }

    /// Navnet på dokumentet som kan gjenopprettes.
    pub fn recoverable(&self) -> Option<String> {
        self.backup.found().map(|d| {
            Some(d.metadata.title.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| self.untitled())
        })
    }

    /// Gjenopprett sikkerhetskopien (`accept`) eller forkast den.
    pub fn recover(&mut self, accept: bool) -> Result<(), Message> {
        if accept {
            self.restore(Session::load_document)
        } else if self.backup.decline() {
            self.discard_autosave()
        } else {
            Ok(())
        }
    }

    /// Last sikkerhetskopien inn i økten med `load`. Den regnes ikke som besvart før det har gått
    /// bra, heller ikke hvis lastingen får panic; ellers ville neste autolagring skrive over den.
    fn restore(
        &mut self,
        load: impl FnOnce(&mut Session, &Document) -> Result<(), Message> + Send,
    ) -> Result<(), Message> {
        let Some(document) = self.backup.found() else { return Ok(()) };
        deep::run(&mut self.session, |session| load(session, document))??;
        self.document_replaced();
        // Gjenopprettet innhold har ingen fil ennå, så lagring spør hvor.
        self.session.mark_unsaved();
        self.backup.restored(self.session.document_revision());
        self.warn_if_newer();
        Ok(())
    }

    /// Fjern sikkerhetskopien, f.eks. når brukeren lukker uten å lagre. En kopi fra forrige
    /// kjøring som brukeren ikke har tatt stilling til, blir liggende; bare [`Host::recover`]
    /// avgjør den.
    pub fn discard_autosave(&mut self) -> Result<(), Message> {
        self.backup.remove(self.dir.as_deref(), &self.files)
    }

    /// Brukeren lukker uten å lagre: fjern sikkerhetskopien, og ikke skriv den på nytt for det
    /// samme innholdet.
    pub(crate) fn abandon_changes(&mut self) -> Result<(), Message> {
        self.discard_autosave()?;
        self.backup.skip(self.session.document_revision());
        Ok(())
    }

    /// Jobber som hører til det forrige dokumentet, forkastes.
    fn document_replaced(&mut self) {
        self.animation.clear();
        self.suspect = None;
    }

    /// Nummeret på dokumentet som er åpent; et annet etter «Ny» og «Åpne».
    pub(crate) fn document(&self) -> u64 {
        self.session.view_state().generation
    }

    /// Avvis arbeid som ble bestilt for et dokument som siden er byttet ut.
    pub(crate) fn same_document(&self, document: u64) -> Result<(), Message> {
        if self.document() == document { Ok(()) } else { Err(DOCUMENT_REPLACED) }
    }

    fn remember(&mut self, path: &Path) {
        self.recent.add(path);
        if let Some(dir) = &self.dir
            && !self.files.is_locked(dir, RECENT_FILE)
        {
            // Listen er en bekvemmelighet; at den ikke kan skrives, stopper ingenting.
            let _ = self.recent.save(dir);
        }
    }

    /// Navnet «Lagre som» foreslår.
    pub fn suggested_file_name(&self) -> String {
        let name = self.session.document_state().name.unwrap_or_else(|| self.untitled());
        format!("{name}.{FILE_EXTENSION}")
    }

    /// Lagre til en fil brukeren har valgt.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), Message> {
        deep::run(&mut self.session, |session| session.save_to(path.clone()))??;
        self.remember(&path);
        self.discard_autosave()
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), Message> {
        self.require_reading()?;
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

    pub fn new_document(&mut self) -> Result<(), Message> {
        self.session.new_document();
        self.document_replaced();
        self.discard_autosave()
    }

    pub fn recent_files(&self) -> Vec<RecentDto> {
        if !self.exam_rules().read_files {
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
        assert!(result.unwrap_err().is(ENGINE_PANIC));
        assert!(!host.is_poisoned());
        let mut host = rpc::lock(&host);
        assert!(host.recoverable().is_some(), "sikkerhetskopien regnes ikke som besvart");
        host.recover(true).unwrap();
        assert_eq!(host.session.objects().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
