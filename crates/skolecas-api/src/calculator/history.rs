//! Det kalkulatoren husker: de tidligere utregningene, som `ans` viser til. De hører til appen,
//! ikke til dokumentet, og lagres ikke.

use serde::{Deserialize, Serialize};

use super::MAX_ANSWERS;
use crate::{CalcDto, CalcResult, ErrorDto, Host, Session};

/// En utregning: det brukeren skrev og svaret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcEntry {
    pub source: String,
    pub answer: CalcDto,
}

/// Svaret på `calc_run`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CalcRun {
    /// Utregningen er lagt sist i historikken, som nå har `kept` utregninger; de eldste utover
    /// det er glemt.
    Ok { answer: Box<CalcDto>, kept: usize },
    /// `start` og `end` er posisjoner i UTF-16-enheter. Historikken er uendret.
    Error {
        #[serde(flatten)]
        error: ErrorDto,
        start: usize,
        end: usize,
    },
}

/// Historikken, eldste først.
#[derive(Debug, Default)]
pub(crate) struct History {
    entries: Vec<CalcEntry>,
    /// Det som sist ble tømt, så det kan hentes tilbake.
    cleared: Vec<CalcEntry>,
}

impl History {
    fn run(&mut self, session: &Session, text: &str) -> CalcRun {
        let answers: Vec<String> = self.entries.iter().map(|e| e.answer.reuse.clone()).collect();
        match session.calculate(text, &answers) {
            CalcResult::Ok { answer } => {
                self.entries.push(CalcEntry { source: text.to_owned(), answer: (*answer).clone() });
                let excess = self.entries.len().saturating_sub(MAX_ANSWERS);
                self.entries.drain(..excess);
                CalcRun::Ok { answer, kept: self.entries.len() }
            }
            CalcResult::Error { error, start, end } => CalcRun::Error { error, start, end },
        }
    }

    fn clear(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.cleared = std::mem::take(&mut self.entries);
        true
    }

    /// Hent tilbake det som ble tømt, hvis ingenting er regnet ut siden.
    fn restore(&mut self) {
        if self.entries.is_empty() {
            self.entries = std::mem::take(&mut self.cleared);
        }
    }

    /// Glem alt, også det som kunne hentes tilbake.
    pub(crate) fn forget(&mut self) {
        *self = History::default();
    }
}

impl Host {
    /// Regn ut `text` med de tidligere svarene som `ans`, og husk utregningen.
    pub fn calc_run(&mut self, text: &str) -> CalcRun {
        self.history.run(&self.session, text)
    }

    pub fn calc_history(&self) -> Vec<CalcEntry> {
        self.history.entries.clone()
    }

    /// `true` hvis det var noe å tømme.
    pub fn calc_clear(&mut self) -> bool {
        self.history.clear()
    }

    /// Angre tømmingen. Gir historikken slik den er etterpå.
    pub fn calc_restore(&mut self) -> Vec<CalcEntry> {
        self.history.restore();
        self.calc_history()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(host: &mut Host, text: &str) -> (String, usize) {
        match host.calc_run(text) {
            CalcRun::Ok { answer, kept } => (answer.exact.text, kept),
            CalcRun::Error { error, .. } => panic!("{text}: {error:?}"),
        }
    }

    fn sources(host: &Host) -> Vec<String> {
        host.calc_history().into_iter().map(|e| e.source).collect()
    }

    #[test]
    fn answers_are_remembered_and_referred_to() {
        let mut host = Host::new(None);
        assert!(matches!(host.calc_run("ans"), CalcRun::Error { .. }));
        assert_eq!(run(&mut host, "1/3"), ("1/3".to_owned(), 1));
        assert_eq!(run(&mut host, "ans + 1"), ("4/3".to_owned(), 2));
        assert_eq!(run(&mut host, "ans1 * 6"), ("2".to_owned(), 3));
        // En feil huskes ikke, og et nytt dokument rører ikke historikken.
        assert!(matches!(host.calc_run("1 +"), CalcRun::Error { .. }));
        host.new_document().expect("nytt");
        assert_eq!(sources(&host), ["1/3", "ans + 1", "ans1 * 6"]);
        assert_eq!(run(&mut host, "ans2"), ("4/3".to_owned(), 4));
    }

    #[test]
    fn the_oldest_answers_are_forgotten() {
        let mut host = Host::new(None);
        for n in 1..=MAX_ANSWERS {
            assert_eq!(run(&mut host, &n.to_string()).1, n);
        }
        assert_eq!(run(&mut host, "ans + 1"), ("101".to_owned(), MAX_ANSWERS));
        assert_eq!(sources(&host)[0], "2");
        // Numrene følger det som er igjen.
        assert_eq!(run(&mut host, "ans1").0, "2");
    }

    #[test]
    fn clearing_can_be_undone_until_something_new_is_calculated() {
        let mut host = Host::new(None);
        assert!(!host.calc_clear());
        run(&mut host, "2");
        assert!(host.calc_clear());
        assert!(sources(&host).is_empty());
        assert_eq!(host.calc_restore().len(), 1);
        assert!(host.calc_clear());
        run(&mut host, "3");
        assert_eq!(host.calc_restore().len(), 1);
        assert_eq!(sources(&host), ["3"]);
    }

    #[test]
    fn nothing_from_before_an_exam_is_kept() {
        let mut host = Host::with_exam(None, true);
        run(&mut host, "2");
        host.calc_clear();
        run(&mut host, "3");
        host.start_exam(false, 0).expect("eksamen");
        assert!(host.calc_history().is_empty());
        assert!(host.calc_restore().is_empty());
        // Det som regnes ut under eksamen, står til brukeren tømmer det, også etterpå.
        run(&mut host, "4");
        host.end_exam().expect("slutt");
        assert_eq!(sources(&host), ["4"]);
    }
}
