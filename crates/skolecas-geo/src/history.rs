//! Angreloggen. Objektene deles mellom tilstandene ([`State`] holder dem bak `Arc`), så et steg
//! koster bare objektene det endret. Regnearket lagres som en lapp med cellene som skiller steget
//! fra neste, ikke som et helt ark.

use skolecas_sheet::SheetPatch;

use crate::construction::State;

/// Hele tilstanden, slik grupper og tilbakerulling trenger den.
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub state: State,
    /// Nummeret innholdet hadde.
    pub revision: u64,
}

/// Ett angresteg: tilstanden det går tilbake til, med regnearket som lapp mot tilstanden etter.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    /// Uten regneark.
    state: State,
    /// `None` når steget ikke rørte arket.
    sheet: Option<SheetPatch>,
    revision: u64,
}

impl Entry {
    /// Steget fra `before` til `after`.
    pub fn new(mut before: Snapshot, after: &State) -> Entry {
        let sheet = before.state.sheet.detach(&after.sheet);
        Entry { state: before.state, sheet, revision: before.revision }
    }

    /// Gå til tilstanden steget husker. Gir den, nummeret og steget tilbake til `current`.
    pub fn swap(mut self, mut current: State, revision: u64) -> (State, u64, Entry) {
        let back = self.state.sheet.attach(&mut current.sheet, self.sheet);
        (self.state, self.revision, Entry { state: current, sheet: back, revision })
    }
}
