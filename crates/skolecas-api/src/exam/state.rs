//! Eksamenstilstanden: om en eksamen pågår, hva loggen har fått med seg, og filene i datamappen.
//! Overgangene står her; det de gjør med dokumentet og appen ellers, står i [`super`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use skolecas_doc::Language;
use skolecas_expr::{Message, msg};

use super::record::{ExamEventKind, ExamStatus, ExamSummary, Record, now};
use crate::appdata::AppData;
use crate::errors::Reason;
use crate::exam_policy::{ExamRules, FILES_BUSY};

pub(super) const EXAM_FILE: &str = "exam.json";
/// Ferdige logger heter `exam-log-<sluttid>.json`, med `.ny` før endelsen til loggen er lagret
/// eller lukket.
const LOG_PREFIX: &str = "exam-log-";
const UNSEEN: &str = ".ny.json";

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
    files: u32,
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
    /// Er eksamensmodus avskrudd (`enabled` er false), regnes en eksamen som sto aktiv som ikke
    /// aktiv, så eleven ikke låses inne; filen blir liggende urørt.
    pub(crate) fn resume(dir: Option<&Path>, files: &mut AppData, enabled: bool) -> Exam {
        let mut exam = Exam::default();
        let Some(dir) = dir else { return exam };
        if !enabled {
            exam.finished = Finished::latest(dir);
            return exam;
        }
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

    pub(super) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(super) fn rules(&self) -> ExamRules {
        self.active.as_ref().map_or(ExamRules::FREE, |r| ExamRules::examining(r.block_paste))
    }

    pub(super) fn status(&self) -> ExamStatus {
        let record = self.active.as_ref();
        let finished = self.finished.as_ref();
        ExamStatus {
            active: record.is_some(),
            started: record.map_or(0, |r| r.started),
            now: now(),
            block_paste: record.is_some_and(|r| r.block_paste),
            rules: self.rules(),
            counts: record.map(Record::counts).unwrap_or_default(),
            log: record.is_none() && finished.is_some(),
            log_pending: record.is_none() && finished.is_some_and(|f| f.unseen),
        }
    }

    /// En fil som er i ferd med å bli lest, ville ellers havnet i eksamensdokumentet.
    pub(super) fn require_no_files(&self) -> Result<(), Message> {
        if self.files > 0 || self.dialogs > 0 { Err(FILES_BUSY) } else { Ok(()) }
    }

    /// En filkommando begynner.
    pub(crate) fn file_started(&mut self) {
        self.files += 1;
    }

    /// En filkommando er ferdig.
    pub(crate) fn file_finished(&mut self) {
        self.files = self.files.saturating_sub(1);
    }

    /// Skriv loggen til en ny eksamen. Den gjelder først fra [`Exam::begin`].
    pub(super) fn prepare(
        files: &AppData,
        dir: Option<&Path>,
        block_paste: bool,
        utc_offset_minutes: i32,
    ) -> Result<Record, Message> {
        let mut record = Record {
            started: now(),
            block_paste,
            utc_offset_minutes: utc_offset_minutes.clamp(-14 * 60, 14 * 60),
            ..Record::default()
        };
        record.push(ExamEventKind::Started);
        if let Some(dir) = dir {
            store(files, dir, &record)?;
        }
        Ok(record)
    }

    pub(super) fn begin(&mut self, record: Record) {
        *self = Exam { active: Some(record), ..Exam::default() };
    }

    /// Var en filvelger framme ved tidspunktet `at`? Hendelser kan meldes inn etterpå.
    fn in_dialog(&self, at: u64) -> bool {
        (self.dialogs > 0 && at >= self.dialog_since)
            || self.last_dialog.is_some_and(|(from, to)| (from..=to).contains(&at))
    }

    /// En hendelse fra vinduet eller grensesnittet, som skjedde ved `at`.
    pub(super) fn observe(
        &mut self,
        kind: ExamEventKind,
        at: u64,
        files: &AppData,
        dir: Option<&Path>,
    ) {
        use ExamEventKind as K;
        // Samme fokusbytte meldes gjerne av både vinduet og nettsiden.
        let counted = match kind {
            K::FocusLost if self.in_dialog(at) => {
                (!self.away && !self.away_in_dialog).then_some(K::FocusLostInDialog)
            }
            K::FocusLost => (!self.away).then_some(kind),
            K::FocusGained => (self.away || self.away_in_dialog).then_some(kind),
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
            && self.is_active()
        {
            match kind {
                K::FocusLost => self.away = true,
                K::FocusLostInDialog => self.away_in_dialog = true,
                K::FocusGained => {
                    self.away = false;
                    self.away_in_dialog = false;
                }
                _ => {}
            }
            self.record(kind, at, files, dir);
        }
    }

    fn record(&mut self, kind: ExamEventKind, at: u64, files: &AppData, dir: Option<&Path>) {
        if let Some(record) = &mut self.active {
            record.push_at(kind, at);
            if let Some(dir) = dir {
                // Hendelsen står i minnet selv om fila ikke lar seg skrive.
                let _ = store(files, dir, record);
            }
        }
    }

    /// En filvelger kommer fram (`open`) eller forsvinner. Flere kan være framme samtidig.
    pub(super) fn dialog(&mut self, open: bool, files: &AppData, dir: Option<&Path>) {
        let at = now();
        if open {
            self.dialogs += 1;
            if self.dialogs == 1 {
                self.dialog_since = at;
                self.record(ExamEventKind::FileDialogOpened, at, files, dir);
            }
        } else if self.dialogs > 0 {
            self.dialogs -= 1;
            if self.dialogs == 0 {
                self.last_dialog = Some((self.dialog_since, at));
                self.record(ExamEventKind::FileDialogClosed, at, files, dir);
            }
        }
    }

    /// Avslutt eksamenen. Loggen skrives til datamappen før eksamen regnes som avsluttet.
    pub(super) fn end(
        &mut self,
        files: &AppData,
        dir: Option<&Path>,
    ) -> Result<ExamSummary, Message> {
        let mut record = self.active.take().ok_or(msg!("exam.notActive"))?;
        let before = record.events.len();
        // En velger som fortsatt står framme, regnes fram til slutten.
        if self.dialogs > 0 {
            record.push(ExamEventKind::FileDialogClosed);
        }
        record.push(ExamEventKind::Ended);
        record.ended = Some(now());
        let finished = match dir {
            Some(dir) => match archive(files, dir, &record) {
                Ok(finished) => finished,
                Err(e) => {
                    record.ended = None;
                    record.events.truncate(before);
                    self.active = Some(record);
                    return Err(e);
                }
            },
            None => Finished { record, path: None, unseen: true },
        };
        let summary = finished.record.summary();
        self.finished = Some(finished);
        Ok(summary)
    }

    /// Oppsummeringen av den sist avsluttede eksamenen. Ingen mens en ny pågår.
    pub(super) fn summary(&self) -> Option<ExamSummary> {
        let finished = self.finished.as_ref().filter(|_| !self.is_active())?;
        Some(finished.record.summary())
    }

    /// Loggen er lagret eller lukket: den meldes ikke av seg selv igjen, men beholdes.
    pub(super) fn log_seen(&mut self) {
        let Some(finished) = &mut self.finished else { return };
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

    /// Loggen fra den sist avsluttede eksamenen, på språket `language`.
    pub(super) fn log(&self, language: Language) -> Option<String> {
        self.finished.as_ref().map(|f| f.record.log(language))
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
pub(super) fn store(files: &AppData, dir: &Path, record: &Record) -> Result<(), Message> {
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
