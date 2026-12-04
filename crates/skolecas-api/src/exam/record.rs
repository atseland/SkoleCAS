//! Det loggen fra en eksamen består av: hendelsene, opptellingen og teksten.

use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use skolecas_doc::Language;
use skolecas_expr::{Message, msg};

use crate::exam_policy::ExamRules;

/// Flere hendelser enn dette telles ikke opp; loggen skal ikke kunne fylle disken.
const MAX_EVENTS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExamEventKind {
    Started,
    FocusLost,
    FocusGained,
    CloseAttempt,
    MinimizeAttempt,
    PasteBlocked,
    /// Appen ble startet på nytt mens eksamensmodus var aktiv.
    Restarted,
    Ended,
    FileDialogOpened,
    FileDialogClosed,
    /// Fokus tapt mens en av appens filvelgere var framme. Velgeren tar selv fokus, så dette kan
    /// ikke skilles fra et programbytte; varigheten i loggen er det tilsynet har å gå etter.
    FocusLostInDialog,
}

impl ExamEventKind {
    fn description(self) -> Message {
        match self {
            ExamEventKind::Started => msg!("exam.event.started"),
            ExamEventKind::FocusLost => msg!("exam.event.focusLost"),
            ExamEventKind::FocusGained => msg!("exam.event.focusGained"),
            ExamEventKind::CloseAttempt => msg!("exam.event.closeAttempt"),
            ExamEventKind::MinimizeAttempt => msg!("exam.event.minimizeAttempt"),
            ExamEventKind::PasteBlocked => msg!("exam.event.pasteBlocked"),
            ExamEventKind::Restarted => msg!("exam.event.restarted"),
            ExamEventKind::Ended => msg!("exam.event.ended"),
            ExamEventKind::FileDialogOpened => msg!("exam.event.dialogOpened"),
            ExamEventKind::FileDialogClosed => msg!("exam.event.dialogClosed"),
            ExamEventKind::FocusLostInDialog => msg!("exam.event.focusLostInDialog"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamEvent {
    /// Millisekunder siden 1. januar 1970 (UTC).
    pub at: u64,
    pub kind: ExamEventKind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Record {
    pub(super) started: u64,
    pub(super) ended: Option<u64>,
    pub(super) block_paste: bool,
    /// Forskjellen fra UTC, til klokkeslettene i loggen.
    pub(super) utc_offset_minutes: i32,
    pub(super) events: Vec<ExamEvent>,
}

/// Opptellingen av hendelsene.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExamCounts {
    pub focus_losses: usize,
    pub close_attempts: usize,
    pub minimize_attempts: usize,
    pub paste_blocked: usize,
    pub restarts: usize,
    /// Hvor mange ganger en filvelger har vært framme, og til sammen hvor lenge.
    pub file_dialogs: usize,
    pub dialog_seconds: u64,
    pub dialog_focus_losses: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExamStatus {
    pub active: bool,
    pub started: u64,
    pub now: u64,
    pub block_paste: bool,
    /// Hva som er tillatt nå.
    pub rules: ExamRules,
    #[serde(flatten)]
    pub counts: ExamCounts,
    /// Loggen fra en avsluttet eksamen kan hentes fram. Aldri mens en ny pågår.
    pub log: bool,
    /// Den loggen er verken lagret eller lukket.
    pub log_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExamSummary {
    pub started: u64,
    pub ended: u64,
    #[serde(flatten)]
    pub counts: ExamCounts,
    pub events: Vec<ExamEvent>,
}

impl Record {
    pub(super) fn push(&mut self, kind: ExamEventKind) {
        self.push_at(kind, now());
    }

    pub(super) fn push_at(&mut self, kind: ExamEventKind, at: u64) {
        if self.events.len() < MAX_EVENTS || kind == ExamEventKind::Ended {
            self.events.push(ExamEvent { at, kind });
        }
    }

    /// Hvor lenge filvelgeren som ble lukket ved hendelse `closed`, var framme.
    fn open_for(&self, closed: usize) -> Option<u64> {
        let before = self.events[..closed].iter().rev();
        let opened = before.into_iter().find(|e| e.kind == ExamEventKind::FileDialogOpened)?;
        Some(self.events[closed].at.saturating_sub(opened.at))
    }

    pub(super) fn counts(&self) -> ExamCounts {
        let count = |kind| self.events.iter().filter(|e| e.kind == kind).count();
        ExamCounts {
            focus_losses: count(ExamEventKind::FocusLost),
            close_attempts: count(ExamEventKind::CloseAttempt),
            minimize_attempts: count(ExamEventKind::MinimizeAttempt),
            paste_blocked: count(ExamEventKind::PasteBlocked),
            restarts: count(ExamEventKind::Restarted),
            file_dialogs: count(ExamEventKind::FileDialogOpened),
            dialog_seconds: (0..self.events.len())
                .filter(|i| self.events[*i].kind == ExamEventKind::FileDialogClosed)
                .filter_map(|i| self.open_for(i))
                .sum::<u64>()
                / 1000,
            dialog_focus_losses: count(ExamEventKind::FocusLostInDialog),
        }
    }

    pub(super) fn summary(&self) -> ExamSummary {
        ExamSummary {
            started: self.started,
            ended: self.ended.unwrap_or_else(now),
            counts: self.counts(),
            events: self.events.clone(),
        }
    }

    /// Loggen som tekst på språket `language`.
    pub(super) fn log(&self, language: Language) -> String {
        let offset = self.utc_offset_minutes;
        let ended = self.ended.unwrap_or_else(now);
        let seconds = ended.saturating_sub(self.started) / 1000;
        let counts = self.counts();
        let block = if self.block_paste { msg!("word.on") } else { msg!("word.off") };
        let head = [
            msg!("exam.log.start", time = clock(self.started, offset)),
            msg!("exam.log.end", time = clock(ended, offset)),
            msg!(
                "exam.log.duration",
                hours = seconds / 3600,
                minutes = seconds / 60 % 60,
                seconds = seconds % 60
            ),
            msg!("exam.log.focusLosses", count = counts.focus_losses),
            msg!("exam.log.closeAttempts", count = counts.close_attempts),
            msg!("exam.log.minimizeAttempts", count = counts.minimize_attempts),
            msg!("exam.log.pasteBlocked", count = counts.paste_blocked),
            msg!("exam.log.restarts", count = counts.restarts),
            msg!("exam.log.dialogs", count = counts.file_dialogs, seconds = counts.dialog_seconds),
            msg!("exam.log.dialogFocusLosses", count = counts.dialog_focus_losses),
            msg!("exam.log.pasteRule", state = block),
        ];
        let text = |m: &Message| m.in_language(language.code());
        let line = |m: &Message| format!("{}\r\n", text(m));
        let mut out = format!("{}\r\n", line(&msg!("exam.log.title")));
        out.extend(head.iter().map(line));
        let _ = write!(out, "\r\n{}", line(&msg!("exam.log.events")));
        for (index, event) in self.events.iter().enumerate() {
            let held = (event.kind == ExamEventKind::FileDialogClosed)
                .then(|| self.open_for(index))
                .flatten()
                .map_or_else(String::new, |ms| {
                    format!(" {}", text(&msg!("exam.log.after", seconds = ms / 1000)))
                });
            // Skriving til en `String` kan ikke feile.
            let _ = write!(
                out,
                "{}  {}{held}\r\n",
                clock(event.at, offset),
                text(&event.kind.description())
            );
        }
        let _ = write!(out, "\r\n{}", line(&msg!("exam.log.disclaimer")));
        out
    }
}

/// Tidspunktet nå slik eksamensloggen regner, til hendelser som meldes inn senere.
pub fn exam_clock() -> u64 {
    now()
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Dato og klokkeslett i sonen `offset` minutter fra UTC.
pub(super) fn clock(ms: u64, offset: i32) -> String {
    let seconds = i64::try_from(ms / 1000).unwrap_or(0) + i64::from(offset) * 60;
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Sivil dato fra dagnummer, regnet i 400-årsperioder som begynner 1. mars.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let sign = if offset < 0 { '-' } else { '+' };
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} (UTC{sign}{:02}:{:02})",
        time / 3600,
        time / 60 % 60,
        time % 60,
        offset.abs() / 60,
        offset.abs() % 60,
    )
}
