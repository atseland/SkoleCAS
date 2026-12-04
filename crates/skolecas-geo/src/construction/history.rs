//! Angreloggen: endringer, grupper (transaksjoner og bevegelser) og angre/gjør om.

use std::panic::{self, AssertUnwindSafe};
use std::time::Duration;

use super::{Construction, State};
use crate::defer::DeferPolicy;
use crate::history::{Entry, Snapshot};
use crate::{GeoError, ObjectId, sheet};

/// Hvor mange angresteg som tas vare på.
const HISTORY_LIMIT: usize = 200;

impl Construction {
    fn snapshot(&self) -> Snapshot {
        Snapshot { state: self.state.clone(), revision: self.revision }
    }

    /// Utfør en endring atomisk; ved feil er ingenting endret.
    pub(crate) fn edit<T>(
        &mut self,
        f: impl FnOnce(&mut State) -> Result<T, GeoError>,
    ) -> Result<T, GeoError> {
        if self.loading {
            let value = f(&mut self.state)?;
            self.last_revision += 1;
            self.revision = self.last_revision;
            return Ok(value);
        }
        self.state.deferred.spent = Duration::ZERO;
        let before = self.snapshot();
        // Også en panic ruller endringen tilbake, før den går videre.
        let applied = panic::catch_unwind(AssertUnwindSafe(|| {
            let value = f(&mut self.state)?;
            let changed = before.state != self.state;
            if changed {
                // Celler og objekter som viser til hverandre holdes i takt.
                sheet::settle(&before.state, &mut self.state)?;
            }
            Ok((value, changed))
        }));
        match applied {
            Ok(Ok((v, changed))) => {
                if changed {
                    self.last_revision += 1;
                    self.revision = self.last_revision;
                    if self.groups.is_empty() {
                        self.commit(before);
                    }
                }
                Ok(v)
            }
            Ok(Err(e)) => {
                self.state = before.state;
                Err(e)
            }
            Err(payload) => {
                self.state = before.state;
                panic::resume_unwind(payload)
            }
        }
    }

    fn commit(&mut self, before: Snapshot) {
        self.undo.push(Entry::new(before, &self.state));
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Start en gruppe: alle endringer fram til [`Self::end_group`] blir ett angresteg
    /// (brukes f.eks. rundt en hel drabevegelse). Grupper kan nøstes.
    pub fn begin_group(&mut self) {
        self.groups.push(self.snapshot());
    }

    /// Start en interaktiv bevegelse (draing, glider, animasjon): en gruppe der symbolske
    /// utregninger kan utsettes til den avsluttes med [`Self::end_group`].
    pub fn begin_gesture(&mut self, policy: Option<DeferPolicy>) {
        self.begin_group();
        if self.groups.len() == 1 {
            self.state.deferred.active = policy;
        }
    }

    /// Regn ut det som er utsatt uten å avslutte bevegelsen, f.eks. med jevne mellomrom i en
    /// animasjon. `false` hvis ingenting ventet.
    pub fn refresh_pending(&mut self) -> bool {
        if self.state.deferred.pending.is_empty() {
            return false;
        }
        let policy = self.state.deferred.active;
        self.catch_up();
        self.state.deferred.active = policy;
        true
    }

    /// Regn ut det som er utsatt.
    fn catch_up(&mut self) {
        self.state.deferred.active = None;
        let waiting: Vec<ObjectId> =
            std::mem::take(&mut self.state.deferred.pending).into_iter().collect();
        if !waiting.is_empty() {
            // Bare verdier regnes ut, så endringen kan ikke avvises.
            let _ = self.edit(|state| {
                state.recompute(&waiting);
                Ok(())
            });
        }
    }

    pub fn end_group(&mut self) {
        if self.groups.len() == 1 {
            self.catch_up();
        }
        if let Some(before) = self.groups.pop()
            && self.groups.is_empty()
        {
            if before.state == self.state {
                self.revision = before.revision;
            } else {
                self.commit(before);
            }
        }
    }

    /// Forkast endringene i den innerste gruppen. Vinkelenheten hører ikke til endringene og
    /// gjelder fortsatt.
    pub fn cancel_group(&mut self) {
        self.restore_group();
        self.sync_mode();
    }

    /// Gå tilbake til tilstanden den innerste gruppen begynte med, uten å regne noe ut.
    fn restore_group(&mut self) {
        if let Some(before) = self.groups.pop() {
            self.state = before.state;
            self.revision = before.revision;
        }
    }

    /// Forkast alle åpne grupper: tilstanden går tilbake til slik den var da den ytterste
    /// begynte. Til opprydding etter en panic, der gruppene aldri blir avsluttet. Regner ingenting
    /// ut, så den kan ikke feile på det samme en gang til.
    pub fn abandon_groups(&mut self) {
        self.groups.truncate(1);
        self.restore_group();
    }

    /// Utfør flere endringer som ett angresteg; ved feil er ingenting endret.
    pub fn transaction<T>(
        &mut self,
        f: impl FnOnce(&mut Construction) -> Result<T, GeoError>,
    ) -> Result<T, GeoError> {
        self.begin_group();
        let result = f(self);
        match &result {
            Ok(_) => self.end_group(),
            Err(_) => self.cancel_group(),
        }
        result
    }

    fn close_groups(&mut self) {
        while !self.groups.is_empty() {
            self.end_group();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.groups.first().is_some_and(|s| s.state != self.state)
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Angre siste steg. Åpne grupper avsluttes først.
    pub fn undo(&mut self) -> bool {
        self.close_groups();
        let Some(previous) = self.undo.pop() else { return false };
        // En kopi, så tilstanden står igjen hvis byttet får panic.
        let (state, revision, back) = previous.swap(self.state.clone(), self.revision);
        self.redo.push(back);
        (self.state, self.revision) = (state, revision);
        self.sync_mode();
        true
    }

    pub fn redo(&mut self) -> bool {
        self.close_groups();
        let Some(next) = self.redo.pop() else { return false };
        // En kopi, så tilstanden står igjen hvis byttet får panic.
        let (state, revision, back) = next.swap(self.state.clone(), self.revision);
        self.undo.push(back);
        (self.state, self.revision) = (state, revision);
        self.sync_mode();
        true
    }

    /// Tøm angreloggen, f.eks. etter innlasting av et dokument.
    pub fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.groups.clear();
    }
}
