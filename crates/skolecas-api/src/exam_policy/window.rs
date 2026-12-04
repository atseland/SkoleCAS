//! Hva skallet gjør med vinduet under eksamen: hendelsene, lukking, filvelgere og «alltid øverst».
//! Her finnes ingen vindustyper, så reglene prøves uten en app.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::ExamEventKind;

/// En hendelse i vinduet, så langt eksamen bryr seg om den.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    CloseRequested,
    Focused(bool),
    Resized { minimized: bool },
    Other,
}

/// Det skallet gjør med en hendelse under eksamen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PreventClose,
    Report(ExamEventKind),
    /// Sett vinduet tilbake i fullskjerm hvis det har gått ut av den.
    RestoreFullscreen,
    Unminimize,
}

pub fn during_exam(signal: Signal) -> &'static [Action] {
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
pub enum Document {
    Saved,
    Unsaved,
    /// Motoren holder på, så det er ukjent.
    Busy,
}

/// Svaret når vinduet vil lukkes eller appen bes avslutte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    Allow,
    /// Grensesnittet spør om ulagrede endringer.
    Ask,
    /// Eksamen pågår; forsøket loggføres.
    Refuse,
}

pub fn closing(exam: bool, document: Document) -> Closing {
    match (exam, document) {
        (true, _) => Closing::Refuse,
        (false, Document::Saved) => Closing::Allow,
        (false, Document::Unsaved | Document::Busy) => Closing::Ask,
    }
}

/// Skal vinduet ligge øverst? Bare under eksamen, og ikke mens en filvelger ellers ville havnet bak
/// det.
pub fn on_top(exam: bool, dialogs: u32) -> bool {
    exam && dialogs == 0
}

/// Hvor mange filvelgere skallet har framme.
#[derive(Debug, Default)]
pub struct DialogCount(AtomicU32);

/// Så lenge denne lever, er en filvelger framme.
pub struct ShownDialog<'a, F: Fn(u32)> {
    count: &'a DialogCount,
    changed: F,
}

impl DialogCount {
    /// En filvelger kommer fram. `changed` får antallet nå, og igjen når den forsvinner, også om
    /// velgeren får panic.
    pub fn show<F: Fn(u32)>(&self, changed: F) -> ShownDialog<'_, F> {
        changed(self.0.fetch_add(1, Ordering::SeqCst) + 1);
        ShownDialog { count: self, changed }
    }
}

impl<F: Fn(u32)> Drop for ShownDialog<'_, F> {
    fn drop(&mut self) {
        (self.changed)(self.count.0.fetch_sub(1, Ordering::SeqCst) - 1);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::panic::{self, AssertUnwindSafe};

    use super::*;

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

    #[test]
    fn the_dialog_count_comes_down_again_even_when_the_chooser_panics() {
        let count = DialogCount::default();
        let seen = RefCell::new(Vec::new());
        let note = |n| seen.borrow_mut().push(n);
        {
            let _outer = count.show(note);
            let broken = panic::catch_unwind(AssertUnwindSafe(|| {
                let _inner = count.show(note);
                panic!("testpanikk i filvelgeren");
            }));
            assert!(broken.is_err());
        }
        assert_eq!(*seen.borrow(), [1, 2, 1, 0]);
        assert!(on_top(true, seen.borrow().last().copied().unwrap()));
    }
}
