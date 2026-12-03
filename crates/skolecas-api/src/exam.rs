//! Eksamensmodus: nytt tomt dokument, ingen åpning av eksisterende filer, og en logg over når
//! vinduet mistet fokus. Tilstanden skrives til datamappen, så en omstart av appen verken
//! avslutter eksamen eller går ubemerket hen.
//!
//! Dette er ikke en sikker eksamensnettleser; se `docs/eksamensmodus.md`.

use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::Host;
use crate::rpc::lock;

const EXAM_FILE: &str = "exam.json";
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
}

impl ExamEventKind {
    fn description(self) -> &'static str {
        match self {
            ExamEventKind::Started => "Eksamensmodus startet",
            ExamEventKind::FocusLost => "Vinduet mistet fokus",
            ExamEventKind::FocusGained => "Vinduet fikk fokus igjen",
            ExamEventKind::CloseAttempt => "Forsøk på å lukke vinduet",
            ExamEventKind::MinimizeAttempt => "Forsøk på å minimere vinduet",
            ExamEventKind::PasteBlocked => "Innliming utenfra ble stoppet",
            ExamEventKind::Restarted => "Appen ble startet på nytt",
            ExamEventKind::Ended => "Eksamensmodus avsluttet",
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExamStatus {
    pub active: bool,
    pub started: u64,
    pub now: u64,
    pub block_paste: bool,
    #[serde(flatten)]
    pub counts: ExamCounts,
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
        if self.events.len() < MAX_EVENTS || kind == ExamEventKind::Ended {
            self.events.push(ExamEvent { at: now(), kind });
        }
    }

    fn counts(&self) -> ExamCounts {
        let count = |kind| self.events.iter().filter(|e| e.kind == kind).count();
        ExamCounts {
            focus_losses: count(ExamEventKind::FocusLost),
            close_attempts: count(ExamEventKind::CloseAttempt),
            minimize_attempts: count(ExamEventKind::MinimizeAttempt),
            paste_blocked: count(ExamEventKind::PasteBlocked),
            restarts: count(ExamEventKind::Restarted),
        }
    }

    fn log(&self) -> String {
        let offset = self.utc_offset_minutes;
        let ended = self.ended.unwrap_or_else(now);
        let seconds = ended.saturating_sub(self.started) / 1000;
        let counts = self.counts();
        let mut out = String::from("SkoleCAS – eksamenslogg\r\n\r\n");
        // Skriving til en `String` kan ikke feile.
        let _ = write!(
            out,
            "Start: {}\r\nSlutt: {}\r\nVarighet: {} t {} min {} s\r\n\
             Fokus tapt: {}\r\nForsøk på å lukke: {}\r\nForsøk på å minimere: {}\r\n\
             Stoppede innlimninger: {}\r\nOmstarter av appen: {}\r\n\
             Sperre mot innliming utenfra: {}\r\n\r\nHendelser:\r\n",
            clock(self.started, offset),
            clock(ended, offset),
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60,
            counts.focus_losses,
            counts.close_attempts,
            counts.minimize_attempts,
            counts.paste_blocked,
            counts.restarts,
            if self.block_paste { "på" } else { "av" },
        );
        for event in &self.events {
            let _ = write!(out, "{}  {}\r\n", clock(event.at, offset), event.kind.description());
        }
        out.push_str(
            "\r\nLoggen er ikke signert og beviser ikke at ingen har jukset. SkoleCAS er ikke en \
             sikker eksamensnettleser.\r\n",
        );
        out
    }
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

/// Så lenge denne lever, regnes en filvelger som framme.
pub(crate) struct FileDialog<'a>(&'a Mutex<Host>);

impl<'a> FileDialog<'a> {
    pub(crate) fn open(host: &'a Mutex<Host>) -> Self {
        lock(host).exam_dialog(true);
        FileDialog(host)
    }
}

impl Drop for FileDialog<'_> {
    fn drop(&mut self) {
        lock(self.0).exam_dialog(false);
    }
}

/// Eksamenstilstanden i appen.
#[derive(Debug, Default)]
pub(crate) struct Exam {
    active: Option<Record>,
    /// Den sist avsluttede, til loggen er lagret.
    finished: Option<Record>,
    /// Vinduet har mistet fokus og ikke fått det igjen.
    away: bool,
    /// En filvelger er framme; at vinduet mister fokus til den, telles ikke.
    dialog: bool,
}

impl Exam {
    /// Ta opp igjen en eksamen som pågikk da appen ble avsluttet.
    pub(crate) fn resume(dir: Option<&Path>) -> Exam {
        let mut exam = Exam::default();
        if let Some(dir) = dir
            && let Ok(bytes) = fs::read(dir.join(EXAM_FILE))
        {
            // En uleselig fil gir likevel eksamensmodus; omstarten står i loggen.
            let mut record = serde_json::from_slice::<Record>(&bytes)
                .unwrap_or_else(|_| Record { started: now(), ..Record::default() });
            record.push(ExamEventKind::Restarted);
            // Kan ikke fila skrives nå, prøves det igjen ved neste hendelse.
            let _ = store(dir, &record);
            exam.active = Some(record);
        }
        exam
    }
}

fn store(dir: &Path, record: &Record) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    fs::write(dir.join(EXAM_FILE), json).map_err(|e| e.to_string())
}

impl Host {
    pub fn exam_active(&self) -> bool {
        self.exam.active.is_some()
    }

    pub fn exam_status(&self) -> ExamStatus {
        let record = self.exam.active.as_ref();
        ExamStatus {
            active: record.is_some(),
            started: record.map_or(0, |r| r.started),
            now: now(),
            block_paste: record.is_some_and(|r| r.block_paste),
            counts: record.map(Record::counts).unwrap_or_default(),
        }
    }

    /// Start eksamensmodus med et nytt, tomt dokument. Grensesnittet har spurt om ulagrede
    /// endringer først.
    pub fn start_exam(
        &mut self,
        block_paste: bool,
        utc_offset_minutes: i32,
    ) -> Result<ExamStatus, String> {
        if self.exam_active() {
            return Err("eksamensmodus er allerede aktiv".to_owned());
        }
        if self.recovery.is_some() {
            return Err("svar på spørsmålet om gjenoppretting først".to_owned());
        }
        let mut record = Record {
            started: now(),
            block_paste,
            utc_offset_minutes: utc_offset_minutes.clamp(-14 * 60, 14 * 60),
            ..Record::default()
        };
        record.push(ExamEventKind::Started);
        if let Some(dir) = &self.dir {
            store(dir, &record)?;
        }
        self.new_document()?;
        self.exam = Exam { active: Some(record), ..Exam::default() };
        // --- custom tools --- biblioteket skjules under eksamen.
        self.sync_library();
        // --- animation export --- en eksport fra før eksamen hører ikke med.
        self.animation = None;
        Ok(self.exam_status())
    }

    /// Meld en hendelse fra vinduet eller grensesnittet.
    pub fn exam_event(&mut self, kind: ExamEventKind) -> ExamStatus {
        use ExamEventKind as K;
        let counted = match kind {
            // Samme fokusbytte meldes gjerne av både vinduet og nettsiden.
            K::FocusLost => !self.exam.dialog && !self.exam.away,
            K::FocusGained => self.exam.away,
            K::CloseAttempt | K::MinimizeAttempt | K::PasteBlocked => true,
            K::Started | K::Restarted | K::Ended => false,
        };
        if counted && let Some(record) = &mut self.exam.active {
            match kind {
                K::FocusLost => self.exam.away = true,
                K::FocusGained => self.exam.away = false,
                _ => {}
            }
            record.push(kind);
            if let Some(dir) = &self.dir {
                // Hendelsen står i minnet selv om fila ikke lar seg skrive.
                let _ = store(dir, record);
            }
        }
        self.exam_status()
    }

    pub(crate) fn exam_dialog(&mut self, open: bool) {
        self.exam.dialog = open;
    }

    /// Avslutt eksamensmodus. Dokumentet blir stående, så det kan lagres.
    pub fn end_exam(&mut self) -> Result<ExamSummary, String> {
        let mut record = self.exam.active.take().ok_or("eksamensmodus er ikke aktiv")?;
        record.push(ExamEventKind::Ended);
        let ended = now();
        record.ended = Some(ended);
        if let Some(dir) = &self.dir {
            match fs::remove_file(dir.join(EXAM_FILE)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    self.exam.active = Some(record);
                    return Err(e.to_string());
                }
                _ => {}
            }
        }
        let summary = ExamSummary {
            started: record.started,
            ended,
            counts: record.counts(),
            events: record.events.clone(),
        };
        self.exam.finished = Some(record);
        // --- custom tools ---
        self.sync_library();
        Ok(summary)
    }

    /// Loggen fra den sist avsluttede eksamenen.
    pub fn exam_log(&self) -> Option<String> {
        self.exam.finished.as_ref().map(Record::log)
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
        host.start_exam(true, 60).unwrap();
        assert!(host.session.objects().is_empty());
        assert!(host.start_exam(true, 60).is_err());

        host.exam_event(ExamEventKind::FocusLost);
        host.exam_event(ExamEventKind::FocusLost);
        host.exam_event(ExamEventKind::FocusGained);
        // En filvelger tar fokus uten at det telles.
        host.exam_dialog(true);
        host.exam_event(ExamEventKind::FocusLost);
        host.exam_dialog(false);
        assert!(host.open(dir.join("x.skcas")).is_err());
        assert!(host.recent_files().is_empty());

        let mut host = Host::new(Some(dir.clone()));
        let status = host.exam_status();
        assert!(status.active && status.block_paste);
        assert_eq!((status.counts.focus_losses, status.counts.restarts), (1, 1));
        let summary = host.end_exam().unwrap();
        assert_eq!(summary.counts.focus_losses, 1);
        assert!(host.exam_log().unwrap().contains("Fokus tapt: 1"));
        assert!(!Host::new(Some(dir.clone())).exam_active());
        let _ = fs::remove_dir_all(dir);
    }
}
