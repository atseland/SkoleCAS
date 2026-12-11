//! Vern mot panic i motoren: kommandoen svarer med en feil, og økten ryddes før noen andre får se
//! den, så en halvferdig tilstand verken vises, lagres eller kopieres til side.
//!
//! Konstruksjonen ruller selv tilbake en endring som får panic. Her forkastes i tillegg alt som
//! varer lenger enn én endring: åpne grupper (en transaksjon eller en bevegelse), påbegynte verktøy
//! og eksporter. Lar dokumentet seg likevel ikke skrive ut etterpå, røres ikke sikkerhetskopien.

use crate::ErrorDto;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;

use crate::Host;

/// Svaret på en kommando som fikk panic. Grensesnittet kjenner koden og oversetter den.
pub const ENGINE_PANIC: &str = "enginePanic";

/// Meldingen om [`ENGINE_PANIC`].
pub fn engine_panic() -> Message {
    msg!("enginePanic")
}

/// Lås verten. Fikk noen panic mens de holdt låsen, ryddes økten før den gis videre.
pub fn lock(host: &Mutex<Host>) -> MutexGuard<'_, Host> {
    host.lock().unwrap_or_else(|poisoned| {
        let mut found = poisoned.into_inner();
        found.recover_after_panic();
        host.clear_poison();
        found
    })
}

/// Låsen hvis den er ledig nå. Venter aldri og rydder aldri, så den kan brukes fra hovedtråden.
pub fn try_lock(host: &Mutex<Host>) -> Option<MutexGuard<'_, Host>> {
    host.try_lock().ok()
}

/// Kjør `f` på verten. En panic blir til [`ENGINE_PANIC`], og økten ryddes mens låsen holdes.
pub fn guarded<T, E: From<Message>>(
    host: &Mutex<Host>,
    f: impl FnOnce(&mut Host) -> Result<T, E>,
) -> Result<T, E> {
    let mut found = lock(host);
    panic::catch_unwind(AssertUnwindSafe(|| f(&mut found))).unwrap_or_else(|_| {
        found.recover_after_panic();
        Err(engine_panic().into())
    })
}

/// [`crate::rpc::call`] med vern mot panic.
pub fn call_guarded(host: &Mutex<Host>, command: &str, args: Value) -> Result<Value, ErrorDto> {
    guarded(host, |host| crate::rpc::call(host, command, args))
}

/// Som [`guarded`] for arbeid som selv tar låsen i korte perioder.
pub(crate) fn catching<T>(
    host: &Mutex<Host>,
    f: impl FnOnce() -> Result<T, Message>,
) -> Result<T, Message> {
    panic::catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        // Fikk den panic med låsen, rydder dette.
        drop(lock(host));
        Err(engine_panic())
    })
}

impl Host {
    /// Rydd etter en panic. Kan trygt kalles flere ganger.
    pub(crate) fn recover_after_panic(&mut self) {
        self.session.recover_after_panic();
        self.animation.clear();
        // Prøv at dokumentet kan skrives ut. Går ikke det, beholdes den forrige sikkerhetskopien.
        let revision = self.document_revision();
        let writable = panic::catch_unwind(AssertUnwindSafe(|| self.to_document().is_ok()));
        self.suspect = (!writable.unwrap_or(false)).then_some(revision);
    }
}

/// Panic på bestilling, til testene. Finnes ikke i en utgivelse.
#[cfg(debug_assertions)]
#[expect(clippy::expect_used, reason = "bare i debug-bygg, til testene; uttrykket er fast")]
pub(crate) fn test_panic(host: &mut Host, args: Value) -> Result<Value, Message> {
    use skolecas_geo::Definition;

    let add = |c: &mut skolecas_geo::Construction| {
        let expr = c.parse("halvferdig = 1").expect("uttrykket er gyldig");
        c.add(Definition::Expression(expr))
    };
    match args["during"].as_str() {
        Some("transaction") => {
            let _ = host.session.construction_mut().transaction(|c| -> Result<(), _> {
                add(c)?;
                panic!("testpanikk i en transaksjon")
            });
        }
        Some("gesture") => {
            host.session.continue_gesture(Some((u64::MAX, u64::MAX)));
            let _ = add(&mut host.session.surface.construction);
        }
        _ => {}
    }
    panic!("testpanikk")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::rpc::{self, FileChooser};

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("skolecas-guard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn seen(host: &Mutex<Host>) -> (Value, u64, bool, bool) {
        let mut host = lock(host);
        let objects = rpc::call(&mut host, "objects", json!({})).unwrap();
        let state = host.document_state();
        (objects, host.document_revision(), state.dirty, state.can_undo)
    }

    #[test]
    fn a_panic_answers_with_an_error_and_leaves_nothing_half_done() {
        let host = Mutex::new(Host::new(None));
        call_guarded(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
        for during in ["nothing", "transaction", "gesture"] {
            let before = seen(&host);
            let result = call_guarded(&host, "test_panic", json!({ "during": during }));
            assert_eq!(result.unwrap_err().code, ENGINE_PANIC, "{during}");
            assert!(!host.is_poisoned());
            assert_eq!(seen(&host), before, "{during}");
        }
        // Motoren svarer som før, og angreloggen er hel.
        call_guarded(&host, "eval_input", json!({ "text": "b = a + 1" })).unwrap();
        assert_eq!(call_guarded(&host, "undo", json!({})).unwrap(), true);
        assert_eq!(call_guarded(&host, "undo", json!({})).unwrap(), true);
        assert!(lock(&host).session.objects().is_empty());
    }

    #[test]
    fn a_panic_outside_the_guard_is_cleaned_up_by_the_next_lock() {
        let host = Mutex::new(Host::new(None));
        let panicked = panic::catch_unwind(AssertUnwindSafe(|| {
            rpc::call(&mut lock(&host), "test_panic", json!({ "during": "gesture" }))
        }));
        assert!(panicked.is_err() && host.is_poisoned());
        assert!(try_lock(&host).is_none(), "hovedtråden skal ikke rydde");
        assert!(lock(&host).session.objects().is_empty());
        assert!(!host.is_poisoned());
    }

    #[test]
    fn a_panicking_file_command_answers_with_an_error() {
        struct Broken;
        impl FileChooser for Broken {
            fn open_path(&self) -> Option<PathBuf> {
                panic!("testpanikk i filvelgeren")
            }
            fn save_path(&self, _: &str) -> Option<PathBuf> {
                self.open_path()
            }
        }
        let host = Mutex::new(Host::with_exam(None, true));
        for command in ["save", "open", "export_markdown"] {
            let result = rpc::call_file(&host, command, json!({}), &Broken);
            assert_eq!(result.unwrap_err().code, ENGINE_PANIC, "{command}");
        }
        // Tellerne for filkommandoer og filvelgere henger ikke igjen.
        lock(&host).start_exam(false, 0).unwrap();
    }

    #[test]
    fn a_document_that_cannot_be_written_leaves_the_backup_alone() {
        let dir = folder("suspect");
        let host = Mutex::new(Host::new(Some(dir.clone())));
        call_guarded(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
        lock(&host).autosave().unwrap();
        let backup = skolecas_doc::autosave_path(&dir);
        let good = fs::read(&backup).unwrap();
        call_guarded(&host, "eval_input", json!({ "text": "b = 2" })).unwrap();
        {
            let mut host = lock(&host);
            host.suspect = Some(host.document_revision());
            host.autosave().unwrap();
        }
        assert_eq!(fs::read(&backup).unwrap(), good);
        // En ny endring prøves igjen.
        call_guarded(&host, "eval_input", json!({ "text": "c = 3" })).unwrap();
        lock(&host).autosave().unwrap();
        assert_ne!(fs::read(&backup).unwrap(), good);
        let _ = fs::remove_dir_all(dir);
    }
}
