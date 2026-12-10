//! Sikkerhetskopien i datamappen: den som skrives mens brukeren jobber, og den forrige kjøring
//! etterlot.

use skolecas_doc::Document;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::Path;

use crate::appdata::AppData;
use crate::errors::Reason;

const AUTOSAVE_FILE: &str = "autosave.skcas";

#[derive(Default)]
pub(crate) struct Backup {
    /// Kopien fra forrige kjøring, til brukeren har tatt stilling til den.
    found: Option<Document>,
    /// Innholdsnummeret i den siste kopien som er skrevet.
    written: Option<u64>,
}

impl Backup {
    /// Se etter en kopi forrige kjøring etterlot.
    pub(crate) fn find(dir: &Path, files: &mut AppData) -> Backup {
        let found = skolecas_doc::recover_autosave(dir).unwrap_or_else(|_| {
            // En skadet kopi flyttes til side, så den ikke overskrives og ikke meldes igjen.
            files.set_aside(dir, AUTOSAVE_FILE);
            None
        });
        Backup { found, written: None }
    }

    /// Kopien brukeren ikke har tatt stilling til.
    pub(crate) fn found(&self) -> Option<&Document> {
        self.found.as_ref()
    }

    /// Brukeren vil ikke ha den. `true` hvis det var en.
    pub(crate) fn decline(&mut self) -> bool {
        self.found.take().is_some()
    }

    /// Den er lastet inn og er nå innholdet `revision`, som kopien på disk fortsatt står for.
    pub(crate) fn restored(&mut self, revision: u64) {
        self.found = None;
        self.written = Some(revision);
    }

    /// Skal innholdet `revision` kopieres nå? Er alt lagret (`dirty` usann), fjernes kopien her.
    /// Innholdet `suspect` skrives ikke. Etter skrivingen meldes det med [`Backup::written`].
    pub(crate) fn due(
        &mut self,
        dir: &Path,
        files: &AppData,
        dirty: bool,
        revision: u64,
        suspect: Option<u64>,
    ) -> Result<bool, Message> {
        // En kopi brukeren ikke har tatt stilling til, skal ikke overskrives.
        if self.found.is_some() {
            return Ok(false);
        }
        if files.is_locked(dir, AUTOSAVE_FILE) {
            return Err(msg!("file.oldBackup"));
        }
        if !dirty {
            if self.written.take().is_some() {
                skolecas_doc::discard_autosave(dir).map_err(Reason::reason)?;
            }
            return Ok(false);
        }
        Ok(self.written != Some(revision) && suspect != Some(revision))
    }

    /// Innholdet `revision` er kopiert.
    pub(crate) fn written(&mut self, revision: u64) {
        self.written = Some(revision);
    }

    /// Fjern kopien i `dir`. En fra forrige kjøring som brukeren ikke har tatt stilling til, blir
    /// liggende.
    pub(crate) fn remove(&mut self, dir: Option<&Path>, files: &AppData) -> Result<(), Message> {
        self.written = None;
        let Some(dir) = dir else { return Ok(()) };
        if self.found.is_some() || files.is_locked(dir, AUTOSAVE_FILE) {
            return Ok(());
        }
        skolecas_doc::discard_autosave(dir).map_err(Reason::reason)
    }

    /// Innholdet `revision` skal ikke kopieres igjen.
    pub(crate) fn skip(&mut self, revision: u64) {
        self.written = Some(revision);
    }
}
