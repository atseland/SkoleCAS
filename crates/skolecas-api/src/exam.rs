//! Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.
//! Flagget er `contract::EXAM_MODE_ENABLED`.
//!
//! Eksamensmodus: nytt tomt dokument, ingen åpning av eksisterende filer, og en logg over når
//! vinduet mistet fokus. Tilstanden skrives til datamappen, så en omstart av appen verken
//! avslutter eksamen eller går ubemerket hen.
//!
//! Tilstanden og overgangene ligger i [`Exam`] (`exam/state.rs`), hendelsene og loggteksten i
//! `exam/record.rs`. Her står det eksamen gjør med resten av appen: dokumentet, utklippet,
//! standardvalgene og verktøybiblioteket.
//!
//! Dette er ikke en sikker eksamensnettleser; se `docs/eksamensmodus.md`.

use skolecas_expr::{Message, msg};

use crate::Host;
use crate::exam_policy::{ExamRules, without_free_text};

mod record;
mod state;
#[cfg(test)]
mod tests;

pub use record::{ExamCounts, ExamEvent, ExamEventKind, ExamStatus, ExamSummary, exam_clock};
pub(crate) use state::Exam;

impl Host {
    pub fn exam_active(&self) -> bool {
        self.exam.is_active()
    }

    /// Hva eksamensmodus tillater nå.
    pub fn exam_rules(&self) -> ExamRules {
        self.exam.rules()
    }

    pub fn exam_status(&self) -> ExamStatus {
        self.exam.status()
    }

    /// Starten slik grensesnittet og rpc-laget når den: avvises mens eksamensmodus er avskrudd.
    /// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07), se `contract::EXAM_MODE_ENABLED`.
    pub fn start_exam_checked(
        &mut self,
        block_paste: bool,
        utc_offset_minutes: i32,
    ) -> Result<ExamStatus, Message> {
        if !self.exam_enabled {
            return Err(msg!("exam.disabled"));
        }
        self.start_exam(block_paste, utc_offset_minutes)
    }

    /// Start eksamensmodus med et nytt, tomt dokument. Grensesnittet har spurt om ulagrede
    /// endringer først.
    pub fn start_exam(
        &mut self,
        block_paste: bool,
        utc_offset_minutes: i32,
    ) -> Result<ExamStatus, Message> {
        if self.exam_active() {
            return Err(msg!("exam.alreadyActive"));
        }
        if self.backup.found().is_some() {
            return Err(msg!("exam.recoveryFirst"));
        }
        self.exam.require_no_files()?;
        let record =
            Exam::prepare(&self.files, self.dir.as_deref(), block_paste, utc_offset_minutes)?;
        // Det nye dokumentet skal ikke få fritekst fra appens standardvalg.
        self.session.set_defaults(without_free_text(&self.app.defaults));
        self.new_document()?;
        // Formler kopiert og utregninger gjort før eksamen skal ikke kunne hentes fram under den.
        self.session.clipboard.clear();
        self.history.forget();
        self.exam.begin(record);
        // Biblioteket skjules under eksamen.
        self.sync_library();
        Ok(self.exam_status())
    }

    /// Meld en hendelse fra vinduet eller grensesnittet.
    pub fn exam_event(&mut self, kind: ExamEventKind) -> ExamStatus {
        self.exam_event_at(kind, exam_clock())
    }

    /// Meld en hendelse som skjedde ved `at` (se [`exam_clock`]).
    pub fn exam_event_at(&mut self, kind: ExamEventKind, at: u64) -> ExamStatus {
        self.exam.observe(kind, at, &self.files, self.dir.as_deref());
        self.exam_status()
    }

    /// En filvelger kommer fram (`open`) eller forsvinner. Flere kan være framme samtidig.
    pub(crate) fn exam_dialog(&mut self, open: bool) {
        self.exam.dialog(open, &self.files, self.dir.as_deref());
    }

    /// Avslutt eksamensmodus. Dokumentet blir stående, så det kan lagres. Loggen skrives til
    /// datamappen før eksamen regnes som avsluttet.
    pub fn end_exam(&mut self) -> Result<ExamSummary, Message> {
        let summary = self.exam.end(&self.files, self.dir.as_deref())?;
        self.apply_defaults();
        self.sync_library();
        Ok(summary)
    }

    /// Oppsummeringen av den sist avsluttede eksamenen. Ingen mens en ny pågår.
    pub fn exam_summary(&self) -> Option<ExamSummary> {
        self.exam.summary()
    }

    /// Loggen er lagret eller lukket: den meldes ikke av seg selv igjen, men beholdes.
    pub fn exam_log_seen(&mut self) {
        self.exam.log_seen();
    }

    /// Loggen fra den sist avsluttede eksamenen, på brukerens språk.
    pub fn exam_log(&self) -> Option<String> {
        self.exam.log(self.language())
    }
}
