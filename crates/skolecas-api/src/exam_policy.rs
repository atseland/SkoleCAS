//! Det eksamensmodus tillater, samlet ett sted: hvilke filkommandoer som kan kjøres, når en eksamen
//! kan starte, hva som skjer med vinduet og hvilken fritekst fra før eksamen som holdes utenfor.
//! Loggen og tilstanden ligger i [`crate::exam`].
//!
//! Regelen for filer er at **ingen kommando som leser en fil, kjører mens en eksamen pågår**. Den
//! håndheves to steder: en slik kommando avvises før filvelgeren vises, og en eksamen kan ikke
//! starte mens en filkommando pågår. En ny filkommando må føres inn i [`access`]; uten det
//! regnes den som en som leser.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::rpc::{FileChooser, lock};
use crate::{AppSettings, DocSettings, Host};

pub(crate) const NO_OPENING: Message = msg!("exam.noOpening");
pub(crate) const NO_CLOSING: Message = msg!("exam.noClosing");
pub(crate) const FILES_BUSY: Message = msg!("exam.filesBusy");
pub(crate) const PERSPECTIVES_HIDDEN: Message = msg!("exam.perspectivesHidden");

/// Hva en filkommando gjør med filen brukeren velger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    /// Innholdet i en fil som finnes fra før, kommer inn i appen.
    Reads,
    /// Arbeidet skrives ut.
    Writes,
}

/// Slaget til en filkommando, `None` for en som ikke er ført opp.
pub(crate) fn access(command: &str) -> Option<Access> {
    match command {
        "open" | "sheet_import_csv" | "customtool_import" => Some(Access::Reads),
        "save" | "anim_save" | "customtool_export" | "export_svg" | "export_png"
        | "export_markdown" | "export_csv" | "exam_save_log" | "export_protocol"
        | "sheet_export_csv" => Some(Access::Writes),
        _ => None,
    }
}

/// Så lenge denne lever, pågår en filkommando, og ingen eksamen kan starte.
pub(crate) struct FileCommand<'a>(&'a Mutex<Host>);

impl<'a> FileCommand<'a> {
    /// Avviser en kommando eksamen ikke tillater, under samme lås som den teller den.
    pub(crate) fn begin(host: &'a Mutex<Host>, command: &str) -> Result<Self, Message> {
        let mut found = lock(host);
        if found.exam_active() && access(command) != Some(Access::Writes) {
            return Err(NO_OPENING);
        }
        found.exam.files += 1;
        Ok(FileCommand(host))
    }
}

impl Drop for FileCommand<'_> {
    fn drop(&mut self) {
        let mut found = lock(self.0);
        found.exam.files = found.exam.files.saturating_sub(1);
    }
}

/// Filvelgeren, med beskjed til eksamensloggen mens den er framme.
pub(crate) struct Watched<'a> {
    pub(crate) host: &'a Mutex<Host>,
    pub(crate) chooser: &'a dyn FileChooser,
}

struct Shown<'a>(&'a Mutex<Host>);

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        lock(self.0).exam_dialog(false);
    }
}

impl Watched<'_> {
    fn show<T>(&self, ask: impl FnOnce(&dyn FileChooser) -> T) -> T {
        lock(self.host).exam_dialog(true);
        let _shown = Shown(self.host);
        ask(self.chooser)
    }
}

impl FileChooser for Watched<'_> {
    fn open_path(&self) -> Option<PathBuf> {
        self.show(|c| c.open_path())
    }

    fn save_path(&self, suggested: &str) -> Option<PathBuf> {
        self.show(|c| c.save_path(suggested))
    }

    fn open_tools_path(&self) -> Option<PathBuf> {
        self.show(|c| c.open_tools_path())
    }

    fn save_tools_path(&self, suggested: &str) -> Option<PathBuf> {
        self.show(|c| c.save_tools_path(suggested))
    }

    fn open_csv_path(&self) -> Option<PathBuf> {
        self.show(|c| c.open_csv_path())
    }

    fn save_csv_path(&self, suggested: &str) -> Option<PathBuf> {
        self.show(|c| c.save_csv_path(suggested))
    }
}

/// Dokumentvalgene uten teksten eleven kan ha skrevet inn i dem.
pub(crate) fn without_free_text(defaults: &DocSettings) -> DocSettings {
    let mut out = defaults.clone();
    for view in [&mut out.graphics, &mut out.graphics2] {
        view.x_label.clear();
        view.y_label.clear();
    }
    out
}

impl Host {
    /// Skjules tekst lagret utenfor dokumentet (perspektiver, aksetitler, verktøy)?
    pub(crate) fn exam_hides_stored_text(&self) -> bool {
        self.exam_active()
    }

    /// Appens valg slik de kan vises nå.
    pub(crate) fn visible_settings(&self) -> AppSettings {
        let mut out = self.app.clone();
        if self.exam_hides_stored_text() {
            out.defaults = without_free_text(&out.defaults);
        }
        out
    }

    /// Nye valg fra grensesnittet. Det som er skjult for det, beholdes slik det var lagret.
    pub(crate) fn keeping_hidden_text(&self, mut new: AppSettings) -> AppSettings {
        if self.exam_hides_stored_text() {
            let old = &self.app.defaults;
            for (new, old) in [
                (&mut new.defaults.graphics, &old.graphics),
                (&mut new.defaults.graphics2, &old.graphics2),
            ] {
                new.x_label.clone_from(&old.x_label);
                new.y_label.clone_from(&old.y_label);
            }
        }
        new
    }

    /// Gi økten valgene nye dokumenter skal få.
    pub(crate) fn apply_defaults(&mut self) {
        let defaults = self.visible_settings().defaults;
        self.session.set_defaults(defaults);
        self.session.set_language(self.language());
    }

    /// Dokumentet kan ikke lukkes under eksamen; forsøket loggføres.
    pub(crate) fn refuse_closing(&mut self) -> Result<(), Message> {
        if !self.exam_active() {
            return Ok(());
        }
        self.exam_event(crate::ExamEventKind::CloseAttempt);
        Err(NO_CLOSING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::FILE_COMMANDS;

    #[test]
    fn every_file_command_has_been_classified() {
        for command in FILE_COMMANDS {
            assert!(access(command).is_some(), "{command} mangler i exam_policy::access");
        }
    }

    #[test]
    fn an_unknown_file_command_is_refused_during_an_exam() {
        let host = Mutex::new(Host::new(None));
        assert!(FileCommand::begin(&host, "ny_import").is_ok());
        lock(&host).start_exam(false, 0).unwrap();
        assert!(FileCommand::begin(&host, "ny_import").is_err());
        for command in FILE_COMMANDS {
            let allowed = FileCommand::begin(&host, command).is_ok();
            assert_eq!(allowed, access(command) == Some(Access::Writes), "{command}");
        }
    }
}
