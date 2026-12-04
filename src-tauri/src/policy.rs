//! Skallets beslutninger uten vindu og app, så de kan prøves for seg: filtypene i filvelgerne, og
//! hva som skjer når vinduet lukkes, mister fokus eller appen bes avslutte. Eksamensreglene for
//! filer og innhold ligger i motoren (`skolecas_api`, `exam_policy.rs`).

use std::path::Path;

use skolecas_api::{ExamEventKind, Language};

/// Navn og endelser i en filvelger.
pub(crate) type Filter = (&'static str, &'static [&'static str]);

pub(crate) const FILTER: Filter = ("SkoleCAS", &["skcas"]);
// --- custom tools ---
pub(crate) fn tool_filter(language: Language) -> Filter {
    (language.pick("SkoleCAS-verktøy", "SkoleCAS-verktøy", "SkoleCAS tools"), &["skverktøy"])
}
// --- sheet ---
pub(crate) const CSV_FILTER: Filter = ("CSV", &["csv", "tsv", "txt"]);

/// Filtypen i lagredialogen, etter endelsen på det foreslåtte navnet.
pub(crate) fn filter(suggested: &str, language: Language) -> Filter {
    match Path::new(suggested).extension().and_then(|e| e.to_str()) {
        Some("svg") => ("SVG", &["svg"]),
        Some("png") => ("PNG", &["png"]),
        Some("md") => ("Markdown", &["md"]),
        Some("csv") => ("CSV", &["csv"]),
        Some("txt") => (language.pick("Tekst", "Tekst", "Text"), &["txt"]),
        // --- animation export ---
        Some("gif") => ("GIF", &["gif"]),
        Some("zip") => ("Zip", &["zip"]),
        // --- custom tools ---
        Some("skverktøy") => tool_filter(language),
        _ => FILTER,
    }
}

/// En hendelse i vinduet, så langt eksamen bryr seg om den.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    CloseRequested,
    Focused(bool),
    Resized { minimized: bool },
    Other,
}

/// Det skallet gjør med en hendelse under eksamen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    PreventClose,
    Report(ExamEventKind),
    /// Sett vinduet tilbake i fullskjerm hvis det har gått ut av den.
    RestoreFullscreen,
    Unminimize,
}

pub(crate) fn during_exam(signal: Signal) -> &'static [Action] {
    use Action::{PreventClose, Report, RestoreFullscreen, Unminimize};
    use ExamEventKind as K;
    match signal {
        Signal::CloseRequested => &[PreventClose, Report(K::CloseAttempt)],
        Signal::Focused(false) => &[Report(K::FocusLost)],
        Signal::Focused(true) => &[Report(K::FocusGained), RestoreFullscreen],
        Signal::Resized { minimized: true } => &[Report(K::MinimizeAttempt), Unminimize],
        Signal::Resized { minimized: false } | Signal::Other => &[],
    }
}

/// Det hovedtråden vet om dokumentet uten å vente på motoren.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Document {
    Saved,
    Unsaved,
    /// Motoren holder på, så det er ukjent.
    Busy,
}

/// Svaret når vinduet vil lukkes eller appen bes avslutte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closing {
    Allow,
    /// Grensesnittet spør om ulagrede endringer.
    Ask,
    /// Eksamen pågår; forsøket loggføres.
    Refuse,
}

pub(crate) fn closing(exam: bool, document: Document) -> Closing {
    match (exam, document) {
        (true, _) => Closing::Refuse,
        (false, Document::Saved) => Closing::Allow,
        (false, Document::Unsaved | Document::Busy) => Closing::Ask,
    }
}

/// Skal vinduet ligge øverst? Bare under eksamen, og ikke mens en filvelger ellers ville havnet bak
/// det.
pub(crate) fn on_top(exam: bool, dialogs: u32) -> bool {
    exam && dialogs == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_follows_the_suggested_name() {
        for (name, extension) in [
            ("a.skcas", "skcas"),
            ("a.svg", "svg"),
            ("a.png", "png"),
            ("a.md", "md"),
            ("a.csv", "csv"),
            ("a – eksamenslogg.txt", "txt"),
            ("a.gif", "gif"),
            ("a.zip", "zip"),
            ("verktøy.skverktøy", "skverktøy"),
            ("uten endelse", "skcas"),
        ] {
            assert_eq!(filter(name, Language::Nb).1, [extension], "{name}");
        }
    }

    #[test]
    fn the_filter_names_follow_the_language() {
        assert_eq!(filter("a.txt", Language::Nb).0, "Tekst");
        assert_eq!(filter("a.txt", Language::En).0, "Text");
        assert_eq!(filter("v.skverktøy", Language::En).0, "SkoleCAS tools");
        assert_eq!(tool_filter(Language::Nn).0, "SkoleCAS-verktøy");
    }

    #[test]
    fn during_an_exam_closing_and_minimizing_are_stopped_and_logged() {
        use Action::{PreventClose, Report, Unminimize};
        use ExamEventKind as K;
        assert_eq!(during_exam(Signal::CloseRequested), [PreventClose, Report(K::CloseAttempt)]);
        assert_eq!(during_exam(Signal::Focused(false)), [Report(K::FocusLost)]);
        assert!(during_exam(Signal::Focused(true)).contains(&Report(K::FocusGained)));
        assert_eq!(
            during_exam(Signal::Resized { minimized: true }),
            [Report(K::MinimizeAttempt), Unminimize]
        );
        assert!(during_exam(Signal::Resized { minimized: false }).is_empty());
        assert!(during_exam(Signal::Other).is_empty());
    }

    #[test]
    fn closing_asks_unless_everything_is_saved_and_never_succeeds_during_an_exam() {
        for document in [Document::Saved, Document::Unsaved, Document::Busy] {
            assert_eq!(closing(true, document), Closing::Refuse);
        }
        assert_eq!(closing(false, Document::Saved), Closing::Allow);
        assert_eq!(closing(false, Document::Unsaved), Closing::Ask);
        assert_eq!(closing(false, Document::Busy), Closing::Ask);
    }

    #[test]
    fn the_window_stays_on_top_only_during_an_exam_without_a_dialog() {
        assert!(on_top(true, 0));
        assert!(!on_top(true, 1) && !on_top(true, 2) && !on_top(false, 0));
    }
}
