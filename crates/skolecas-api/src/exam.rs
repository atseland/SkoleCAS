//! Eksamensmodus: nytt tomt dokument, ingen åpning av eksisterende filer, og en logg over når
//! vinduet mistet fokus. Tilstanden skrives til datamappen, så en omstart av appen verken
//! avslutter eksamen eller går ubemerket hen.
//!
//! Dette er ikke en sikker eksamensnettleser; se `docs/eksamensmodus.md`.

use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use skolecas_doc::Language;

use crate::Host;
use crate::appdata::AppData;
use crate::exam_policy::{ExamRules, FILES_BUSY, without_free_text};

const EXAM_FILE: &str = "exam.json";
/// Ferdige logger heter `exam-log-<sluttid>.json`, med `.ny` før endelsen til loggen er lagret
/// eller lukket.
const LOG_PREFIX: &str = "exam-log-";
const UNSEEN: &str = ".ny.json";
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
struct Record {
    started: u64,
    ended: Option<u64>,
    block_paste: bool,
    /// Forskjellen fra UTC, til klokkeslettene i loggen.
    utc_offset_minutes: i32,
    events: Vec<ExamEvent>,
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
    fn push(&mut self, kind: ExamEventKind) {
        self.push_at(kind, now());
    }

    fn push_at(&mut self, kind: ExamEventKind, at: u64) {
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

    fn counts(&self) -> ExamCounts {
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

    fn summary(&self) -> ExamSummary {
        ExamSummary {
            started: self.started,
            ended: self.ended.unwrap_or_else(now),
            counts: self.counts(),
            events: self.events.clone(),
        }
    }

    /// Loggen som tekst på språket `language`.
    fn log(&self, language: Language) -> String {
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

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Dato og klokkeslett i sonen `offset` minutter fra UTC.
fn clock(ms: u64, offset: i32) -> String {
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

/// Eksamenstilstanden i appen.
#[derive(Debug, Default)]
pub(crate) struct Exam {
    active: Option<Record>,
    /// Den sist avsluttede.
    finished: Option<Finished>,
    /// Vinduet har mistet fokus og ikke fått det igjen.
    away: bool,
    /// Det samme, meldt mens en filvelger var framme.
    away_in_dialog: bool,
    /// Antall filvelgere som er framme, og når den første kom.
    dialogs: u32,
    dialog_since: u64,
    /// Perioden da en filvelger sist var framme.
    last_dialog: Option<(u64, u64)>,
    /// Antall filkommandoer som pågår; se [`crate::exam_policy`].
    pub(crate) files: u32,
}

#[derive(Debug)]
struct Finished {
    record: Record,
    /// Filen i datamappen, når den er skrevet dit.
    path: Option<PathBuf>,
    unseen: bool,
}

impl Exam {
    /// Ta opp igjen en eksamen som pågikk da appen ble avsluttet, og den sist ferdige loggen.
    pub(crate) fn resume(dir: Option<&Path>, files: &mut AppData) -> Exam {
        let mut exam = Exam::default();
        let Some(dir) = dir else { return exam };
        let found = fs::symlink_metadata(dir.join(EXAM_FILE));
        if !matches!(found, Err(e) if e.kind() == io::ErrorKind::NotFound) {
            // En uleselig fil gir likevel eksamensmodus; omstarten står i loggen. Den flyttes til
            // side, så innholdet ikke går tapt.
            let mut record = files
                .read::<Record>(dir, EXAM_FILE)
                .unwrap_or_else(|| Record { started: now(), ..Record::default() });
            if record.ended.is_some() {
                // Appen stoppet mellom avslutningen og arkiveringen.
                exam.finished = Some(Finished::filed(dir, record));
                return exam;
            }
            record.push(ExamEventKind::Restarted);
            // Kan ikke fila skrives nå, prøves det igjen ved neste hendelse.
            let _ = store(files, dir, &record);
            exam.active = Some(record);
        }
        exam.finished = Finished::latest(dir);
        exam
    }

    /// Var en filvelger framme ved tidspunktet `at`? Hendelser kan meldes inn etterpå.
    fn in_dialog(&self, at: u64) -> bool {
        (self.dialogs > 0 && at >= self.dialog_since)
            || self.last_dialog.is_some_and(|(from, to)| (from..=to).contains(&at))
    }
}

impl Finished {
    /// Arkiver den avsluttede loggen som ligger i `exam.json`.
    fn filed(dir: &Path, record: Record) -> Finished {
        let path = dir.join(format!("{LOG_PREFIX}{}{UNSEEN}", record.ended.unwrap_or(0)));
        let moved = fs::rename(dir.join(EXAM_FILE), &path).is_ok();
        Finished { record, path: moved.then_some(path), unseen: true }
    }

    /// Den nyeste ferdige loggen i datamappen.
    fn latest(dir: &Path) -> Option<Finished> {
        let ended = |path: &PathBuf| {
            let rest = path.file_name()?.to_str()?.strip_prefix(LOG_PREFIX)?;
            rest.split('.').next()?.parse::<u64>().ok()
        };
        let path = fs::read_dir(dir)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| ended(p).is_some())
            .max_by_key(ended)?;
        let record = serde_json::from_slice::<Record>(&fs::read(&path).ok()?).ok()?;
        let unseen = path.to_string_lossy().ends_with(UNSEEN);
        Some(Finished { record, path: Some(path), unseen })
    }
}

/// All skriving av `exam.json`: atomisk, og aldri over en uleselig fil som ikke lot seg flytte.
fn store(files: &AppData, dir: &Path, record: &Record) -> Result<(), Message> {
    let json = serde_json::to_vec_pretty(record).map_err(Reason::reason)?;
    files.store(dir, EXAM_FILE, &json)
}

/// Skriv den ferdige loggen, og flytt den bort fra navnet som betyr at eksamen pågår.
fn archive(files: &AppData, dir: &Path, record: &Record) -> Result<Finished, Message> {
    store(files, dir, record)?;
    let path = dir.join(format!("{LOG_PREFIX}{}{UNSEEN}", record.ended.unwrap_or(0)));
    fs::rename(dir.join(EXAM_FILE), &path).map_err(Reason::reason)?;
    Ok(Finished { record: record.clone(), path: Some(path), unseen: true })
}

impl Host {
    pub fn exam_active(&self) -> bool {
        self.exam.active.is_some()
    }

    /// Hva eksamensmodus tillater nå.
    pub fn exam_rules(&self) -> ExamRules {
        self.exam.active.as_ref().map_or(ExamRules::FREE, |r| ExamRules::examining(r.block_paste))
    }

    pub fn exam_status(&self) -> ExamStatus {
        let record = self.exam.active.as_ref();
        let finished = self.exam.finished.as_ref();
        ExamStatus {
            active: record.is_some(),
            started: record.map_or(0, |r| r.started),
            now: now(),
            block_paste: record.is_some_and(|r| r.block_paste),
            rules: self.exam_rules(),
            counts: record.map(Record::counts).unwrap_or_default(),
            log: record.is_none() && finished.is_some(),
            log_pending: record.is_none() && finished.is_some_and(|f| f.unseen),
        }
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
        // En fil som er i ferd med å bli lest, ville ellers havnet i eksamensdokumentet.
        if self.exam.files > 0 || self.exam.dialogs > 0 {
            return Err(FILES_BUSY);
        }
        let mut record = Record {
            started: now(),
            block_paste,
            utc_offset_minutes: utc_offset_minutes.clamp(-14 * 60, 14 * 60),
            ..Record::default()
        };
        record.push(ExamEventKind::Started);
        if let Some(dir) = &self.dir {
            store(&self.files, dir, &record)?;
        }
        // Det nye dokumentet skal ikke få fritekst fra appens standardvalg.
        self.session.set_defaults(without_free_text(&self.app.defaults));
        self.new_document()?;
        // Formler kopiert før eksamen skal ikke kunne limes inn under den.
        self.session.clipboard = None;
        self.exam = Exam { active: Some(record), ..Exam::default() };
        // Biblioteket skjules under eksamen.
        self.sync_library();
        Ok(self.exam_status())
    }

    /// Meld en hendelse fra vinduet eller grensesnittet.
    pub fn exam_event(&mut self, kind: ExamEventKind) -> ExamStatus {
        self.exam_event_at(kind, now())
    }

    /// Meld en hendelse som skjedde ved `at` (se [`exam_clock`]).
    pub fn exam_event_at(&mut self, kind: ExamEventKind, at: u64) -> ExamStatus {
        use ExamEventKind as K;
        // Samme fokusbytte meldes gjerne av både vinduet og nettsiden.
        let counted = match kind {
            K::FocusLost if self.exam.in_dialog(at) => {
                (!self.exam.away && !self.exam.away_in_dialog).then_some(K::FocusLostInDialog)
            }
            K::FocusLost => (!self.exam.away).then_some(kind),
            K::FocusGained => (self.exam.away || self.exam.away_in_dialog).then_some(kind),
            K::CloseAttempt | K::MinimizeAttempt | K::PasteBlocked => Some(kind),
            // Disse meldes bare av motoren selv.
            K::Started
            | K::Restarted
            | K::Ended
            | K::FileDialogOpened
            | K::FileDialogClosed
            | K::FocusLostInDialog => None,
        };
        if let Some(kind) = counted
            && self.exam_active()
        {
            match kind {
                K::FocusLost => self.exam.away = true,
                K::FocusLostInDialog => self.exam.away_in_dialog = true,
                K::FocusGained => {
                    self.exam.away = false;
                    self.exam.away_in_dialog = false;
                }
                _ => {}
            }
            self.record(kind, at);
        }
        self.exam_status()
    }

    fn record(&mut self, kind: ExamEventKind, at: u64) {
        if let Some(record) = &mut self.exam.active {
            record.push_at(kind, at);
            if let Some(dir) = &self.dir {
                // Hendelsen står i minnet selv om fila ikke lar seg skrive.
                let _ = store(&self.files, dir, record);
            }
        }
    }

    /// En filvelger kommer fram (`open`) eller forsvinner. Flere kan være framme samtidig.
    pub(crate) fn exam_dialog(&mut self, open: bool) {
        let at = now();
        if open {
            self.exam.dialogs += 1;
            if self.exam.dialogs == 1 {
                self.exam.dialog_since = at;
                self.record(ExamEventKind::FileDialogOpened, at);
            }
        } else if self.exam.dialogs > 0 {
            self.exam.dialogs -= 1;
            if self.exam.dialogs == 0 {
                self.exam.last_dialog = Some((self.exam.dialog_since, at));
                self.record(ExamEventKind::FileDialogClosed, at);
            }
        }
    }

    /// Avslutt eksamensmodus. Dokumentet blir stående, så det kan lagres. Loggen skrives til
    /// datamappen før eksamen regnes som avsluttet.
    pub fn end_exam(&mut self) -> Result<ExamSummary, Message> {
        let mut record = self.exam.active.take().ok_or(msg!("exam.notActive"))?;
        let before = record.events.len();
        // En velger som fortsatt står framme, regnes fram til slutten.
        if self.exam.dialogs > 0 {
            record.push(ExamEventKind::FileDialogClosed);
        }
        record.push(ExamEventKind::Ended);
        record.ended = Some(now());
        let finished = match &self.dir {
            Some(dir) => match archive(&self.files, dir, &record) {
                Ok(finished) => finished,
                Err(e) => {
                    record.ended = None;
                    record.events.truncate(before);
                    self.exam.active = Some(record);
                    return Err(e);
                }
            },
            None => Finished { record, path: None, unseen: true },
        };
        let summary = finished.record.summary();
        self.exam.finished = Some(finished);
        self.apply_defaults();
        self.sync_library();
        Ok(summary)
    }

    /// Oppsummeringen av den sist avsluttede eksamenen. Ingen mens en ny pågår.
    pub fn exam_summary(&self) -> Option<ExamSummary> {
        let finished = self.exam.finished.as_ref().filter(|_| !self.exam_active())?;
        Some(finished.record.summary())
    }

    /// Loggen er lagret eller lukket: den meldes ikke av seg selv igjen, men beholdes.
    pub fn exam_log_seen(&mut self) {
        let Some(finished) = &mut self.exam.finished else { return };
        finished.unseen = false;
        if let Some(path) = &finished.path
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && let Some(stem) = name.strip_suffix(UNSEEN)
        {
            let seen = path.with_file_name(format!("{stem}.json"));
            // Går ikke omdøpingen, vises loggen en gang til ved neste oppstart.
            if fs::rename(path, &seen).is_ok() {
                finished.path = Some(seen);
            }
        }
    }

    /// Loggen fra den sist avsluttede eksamenen, på brukerens språk.
    pub fn exam_log(&self) -> Option<String> {
        let language = self.language();
        self.exam.finished.as_ref().map(|f| f.record.log(language))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("skolecas-exam-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn dates() {
        assert_eq!(clock(0, 0), "1970-01-01 00:00:00 (UTC+00:00)");
        assert_eq!(clock(1_791_018_000_000, 60), "2026-10-03 10:00:00 (UTC+01:00)");
        assert_eq!(clock(951_782_400_000, -90), "2000-02-28 22:30:00 (UTC-01:30)");
    }

    #[test]
    fn an_exam_survives_a_restart_and_is_logged() {
        let dir = folder("restart");
        let mut host = Host::new(Some(dir.clone()));
        host.session.eval_input("a = 1");
        let existing = dir.join("x.skcas");
        fs::create_dir_all(&dir).unwrap();
        host.save_to(existing.clone()).unwrap();
        host.start_exam(true, 60).unwrap();
        assert!(host.session.objects().is_empty());
        assert!(host.start_exam(true, 60).is_err());

        host.exam_event(ExamEventKind::FocusLost);
        host.exam_event(ExamEventKind::FocusLost);
        host.exam_event(ExamEventKind::FocusGained);
        // Fokus tapt bak en filvelger føres for seg, ikke blant de andre fokustapene.
        host.exam_dialog(true);
        host.exam_event(ExamEventKind::FocusLost);
        host.exam_dialog(false);
        assert_eq!(host.open(existing).unwrap_err(), crate::exam_policy::NO_OPENING);
        assert!(host.recent_files().is_empty());

        let mut host = Host::new(Some(dir.clone()));
        let status = host.exam_status();
        assert!(status.active && status.block_paste);
        assert_eq!((status.counts.focus_losses, status.counts.restarts), (1, 1));
        assert_eq!(status.counts.dialog_focus_losses, 1);
        let summary = host.end_exam().unwrap();
        assert_eq!(summary.counts.focus_losses, 1);
        assert!(host.exam_log().unwrap().contains("Fokus tapt: 1"));
        assert!(!Host::new(Some(dir.clone())).exam_active());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn events_are_judged_by_when_they_happened() {
        let mut host = Host::new(None);
        host.start_exam(false, 0).unwrap();
        let before = now();
        host.exam_dialog(true);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let during = now();
        std::thread::sleep(std::time::Duration::from_millis(3));
        host.exam_dialog(false);
        std::thread::sleep(std::time::Duration::from_millis(3));
        // Meldt inn etter at velgeren er borte, men skjedd mens den var framme.
        let status = host.exam_event_at(ExamEventKind::FocusLost, during);
        assert_eq!((status.counts.focus_losses, status.counts.dialog_focus_losses), (0, 1));
        // Et nytt fokustap etterpå telles selv om vinduet aldri meldte at fokus kom tilbake.
        let status = host.exam_event(ExamEventKind::FocusLost);
        assert_eq!((status.counts.focus_losses, status.counts.dialog_focus_losses), (1, 1));
        let status = host.exam_event(ExamEventKind::FocusGained);
        assert_eq!(status.counts.file_dialogs, 1);
        let status = host.exam_event_at(ExamEventKind::FocusLost, before.saturating_sub(10));
        assert_eq!(status.counts.focus_losses, 2);
    }

    #[test]
    fn a_dialog_still_open_when_the_exam_ends_is_timed_up_to_the_end() {
        let mut host = Host::new(None);
        host.start_exam(false, 0).unwrap();
        host.exam_dialog(true);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let summary = host.end_exam().unwrap();
        let kinds: Vec<_> = summary.events.iter().map(|e| e.kind).collect();
        use ExamEventKind as K;
        assert_eq!(kinds, [K::Started, K::FileDialogOpened, K::FileDialogClosed, K::Ended]);
        assert!(summary.counts.dialog_seconds >= 1);
        // Velgeren lukkes etterpå; loggen røres ikke.
        host.exam_dialog(false);
        assert_eq!(host.exam_summary().unwrap().events.len(), 4);
    }

    #[test]
    fn an_unarchived_log_is_picked_up_after_a_crash() {
        let dir = folder("unarchived");
        let record = Record { started: 1, ended: Some(2), ..Record::default() };
        store(&AppData::default(), &dir, &record).unwrap();
        let host = Host::new(Some(dir.clone()));
        assert!(!host.exam_active());
        assert!(host.exam_status().log_pending);
        let mut again = Host::new(Some(dir.clone()));
        assert!(again.exam_status().log_pending);
        again.exam_log_seen();
        assert!(!Host::new(Some(dir.clone())).exam_status().log_pending);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_log_that_cannot_be_written_keeps_the_exam_going() {
        let dir = folder("unwritable");
        let mut host = Host::new(Some(dir.clone()));
        host.start_exam(false, 0).unwrap();
        // En mappe der filen skal ligge, gjør at den ikke kan skrives.
        fs::remove_file(dir.join(EXAM_FILE)).unwrap();
        fs::create_dir(dir.join(EXAM_FILE)).unwrap();
        assert!(host.end_exam().is_err());
        assert!(host.exam_active());
        fs::remove_dir(dir.join(EXAM_FILE)).unwrap();
        assert_eq!(host.end_exam().unwrap().counts.restarts, 0);
        assert!(Host::new(Some(dir.clone())).exam_log().unwrap().contains("avsluttet"));
        let _ = fs::remove_dir_all(dir);
    }
}
