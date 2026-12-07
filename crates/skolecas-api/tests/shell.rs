//! Regresjonstester for skallet og eksamensmodus (docs/review/2026-12-03/api.md): filkommandoer
//! som krysser eksamensstart eller et dokumentbytte, fritekst og logg rundt eksamen, og jobber som
//! overlever dokumentet.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};
use skolecas_api::ErrorDto;
use skolecas_api::Host;
use skolecas_api::rpc::{self, FILE_COMMANDS, FileChooser, lock};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("skolecas-shell-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(host: &Mutex<Host>, command: &str, args: Value) -> Result<Value, ErrorDto> {
    rpc::call(&mut lock(host), command, args)
}

/// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07), så `exam_start` avvises
/// i rpc-laget. Testene her prøver eksamenslogikken under inngangen og starter den direkte.
fn start_exam_with(host: &Mutex<Host>, block_paste: bool) -> Result<Value, ErrorDto> {
    let status = lock(host).start_exam(block_paste, 0)?;
    Ok(serde_json::to_value(status).unwrap())
}

fn start_exam(host: &Mutex<Host>) -> Result<Value, ErrorDto> {
    start_exam_with(host, true)
}

/// En filvelger som gjør noe mens den står framme, og så «velger» `path`.
struct Chooser<'a> {
    path: Option<PathBuf>,
    meanwhile: RefCell<Box<dyn FnMut() + 'a>>,
    shown: RefCell<usize>,
}

impl<'a> Chooser<'a> {
    fn new(path: Option<PathBuf>, meanwhile: impl FnMut() + 'a) -> Self {
        Chooser { path, meanwhile: RefCell::new(Box::new(meanwhile)), shown: RefCell::new(0) }
    }
}

impl FileChooser for Chooser<'_> {
    fn open_path(&self) -> Option<PathBuf> {
        *self.shown.borrow_mut() += 1;
        (self.meanwhile.borrow_mut())();
        self.path.clone()
    }

    fn save_path(&self, _suggested: &str) -> Option<PathBuf> {
        self.open_path()
    }
}

fn a1(host: &Mutex<Host>) -> String {
    run(host, "sheet_view", json!({ "row": 0, "rows": 3, "col": 0, "cols": 3 }))
        .unwrap()
        .to_string()
}

// Filkommandoer og eksamen mens filvelgeren er framme.

#[test]
fn an_exam_cannot_start_while_a_file_is_being_chosen() {
    let dir = folder("toctou");
    let csv = dir.join("notater.csv");
    fs::write(&csv, "hemmelig;1\n").unwrap();
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    let started = RefCell::new(None);
    let chooser = Chooser::new(Some(csv), || *started.borrow_mut() = Some(start_exam(&host)));
    let _ = rpc::call_file(&host, "sheet_import_csv", json!({ "cell": "A1" }), &chooser);
    assert!(started.borrow().as_ref().unwrap().is_err(), "eksamen startet bak filvelgeren");
    assert!(!lock(&host).exam_active());
    // Etter at velgeren er lukket, går det an.
    start_exam(&host).unwrap();
    assert!(!a1(&host).contains("hemmelig"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn no_file_command_that_reads_runs_during_an_exam() {
    let dir = folder("reading");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    start_exam(&host).unwrap();
    // Alle filkommandoer prøves; de som leser en fil må avvises før filvelgeren vises.
    let reading = ["open", "sheet_import_csv", "customtool_import", "python_open_file"];
    for command in FILE_COMMANDS {
        let args = match command {
            "sheet_import_csv" => json!({ "cell": "A1" }),
            "customtool_import" => json!({ "scope": "document" }),
            "python_open_file" => json!({ "purpose": "program" }),
            "python_export_file" => json!({ "name": "main.py", "text": "" }),
            "python_save_bytes" => json!({ "name": "a.png", "base64": "" }),
            "customtool_export" => json!({ "scope": "document", "names": [] }),
            "export_protocol" => json!({ "format": "html", "language": "nb" }),
            _ => json!({}),
        };
        let chooser = Chooser::new(None, || {});
        let result = rpc::call_file(&host, command, args, &chooser);
        if reading.contains(&command) {
            let error = result.expect_err(command);
            assert_eq!(error.code, "exam.noOpening", "{command}: {error}");
            assert_eq!(*chooser.shown.borrow(), 0, "{command} viste filvelgeren");
        } else if let Err(error) = result {
            assert_ne!(error.code, "exam.noOpening", "{command}: {error}");
        }
    }
    let _ = fs::remove_dir_all(dir);
}

// Fokus og to filkommandoer bak en filvelger.

#[test]
fn lost_focus_behind_a_file_dialog_is_in_the_log() {
    let dir = folder("focus");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    start_exam(&host).unwrap();
    let chooser = Chooser::new(None, || {
        run(&host, "exam_event", json!({ "kind": "focusLost" })).unwrap();
    });
    rpc::call_file(&host, "save", json!({}), &chooser).unwrap();
    run(&host, "exam_end", json!({})).unwrap();
    let log = lock(&host).exam_log().unwrap();
    assert!(log.contains("Vinduet mistet fokus mens en filvelger var framme"), "{log}");
    assert!(log.contains("Filvelger åpnet"), "{log}");
    assert!(log.contains("Filvelger lukket"), "{log}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn two_file_commands_at_once_do_not_close_each_others_dialog() {
    let dir = folder("nested");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    start_exam(&host).unwrap();
    let outer = Chooser::new(None, || {
        let inner = Chooser::new(None, || {});
        rpc::call_file(&host, "save", json!({}), &inner).unwrap();
        // Den ytterste velgeren står fortsatt framme.
        run(&host, "exam_event", json!({ "kind": "focusLost" })).unwrap();
    });
    rpc::call_file(&host, "save", json!({}), &outer).unwrap();
    let counts = lock(&host).exam_status().counts;
    // Ikke tapt, men ført som fokustap bak en velger, og de to regnes som én periode.
    assert_eq!((counts.focus_losses, counts.dialog_focus_losses, counts.file_dialogs), (0, 1, 1));
    let _ = fs::remove_dir_all(dir);
}

// Fritekst fra før eksamen holdes utenfor.

#[test]
fn free_text_from_before_the_exam_stays_outside() {
    let dir = folder("freetext");
    let data = dir.join("data");
    let host = Mutex::new(Host::with_exam(Some(data.clone()), true));
    let layout = json!({ "app": "graph", "perspective": true,
                         "panels": [{ "id": "graphics", "size": 1.0 }] });
    run(&host, "perspective_save", json!({ "name": "s = v*t", "scope": "app", "layout": layout }))
        .unwrap();
    let defaults = json!({ "defaults": { "graphics": { "xLabel": "abc-formelen" },
                                         "graphics2": { "yLabel": "pq-formelen" } } });
    run(&host, "set_app_settings", json!({ "settings": defaults })).unwrap();

    let leaks = |host: &Mutex<Host>| {
        let mut seen = String::new();
        for command in ["perspectives", "app_settings", "view_state"] {
            seen += &run(host, command, json!({})).unwrap().to_string();
        }
        ["s = v*t", "abc-formelen", "pq-formelen"].iter().any(|t| seen.contains(t))
    };
    assert!(leaks(&host));
    start_exam(&host).unwrap();
    assert!(!leaks(&host), "rett etter start");
    run(&host, "new_document", json!({})).unwrap();
    assert!(!leaks(&host), "etter «Ny»");
    // Å endre innstillingene under eksamen verken viser eller sletter de lagrede tekstene.
    let shown = run(&host, "app_settings", json!({})).unwrap();
    run(&host, "set_app_settings", json!({ "settings": shown })).unwrap();
    assert!(!leaks(&host), "etter lagring av innstillinger");
    assert!(
        run(&host, "perspective_save", json!({ "name": "n", "scope": "app", "layout": layout }))
            .is_err()
    );
    // Omstart midt i eksamen.
    let host = Mutex::new(Host::with_exam(Some(data), true));
    assert!(lock(&host).exam_active());
    assert!(!leaks(&host), "etter omstart");
    run(&host, "exam_end", json!({})).unwrap();
    run(&host, "new_document", json!({})).unwrap();
    let seen = run(&host, "perspectives", json!({})).unwrap().to_string()
        + &run(&host, "view_state", json!({})).unwrap().to_string();
    for text in ["s = v*t", "abc-formelen", "pq-formelen"] {
        assert!(seen.contains(text), "{text} ble borte");
    }
    let _ = fs::remove_dir_all(dir);
}

// Eksamensloggen og lukking av vinduet.

#[test]
fn the_log_survives_closing_the_app_before_it_is_saved() {
    let dir = folder("log");
    let data = dir.join("data");
    let host = Mutex::new(Host::with_exam(Some(data.clone()), true));
    start_exam(&host).unwrap();
    run(&host, "exam_event", json!({ "kind": "focusLost" })).unwrap();
    run(&host, "exam_end", json!({})).unwrap();

    let host = Mutex::new(Host::with_exam(Some(data.clone()), true));
    assert!(!lock(&host).exam_active());
    let status = run(&host, "exam_status", json!({})).unwrap();
    assert_eq!((&status["log"], &status["logPending"]), (&json!(true), &json!(true)));
    let summary = run(&host, "exam_summary", json!({})).unwrap();
    assert_eq!(summary["focusLosses"], 1);
    let file = dir.join("logg.txt");
    let chooser = Chooser::new(Some(file.clone()), || {});
    rpc::call_file(&host, "exam_save_log", json!({}), &chooser).unwrap();
    assert!(fs::read_to_string(file).unwrap().contains("Fokus tapt: 1"));

    // Lagret logg meldes ikke igjen, men kan fortsatt hentes.
    let host = Mutex::new(Host::with_exam(Some(data), true));
    let status = run(&host, "exam_status", json!({})).unwrap();
    assert_eq!((&status["log"], &status["logPending"]), (&json!(true), &json!(false)));
    assert!(lock(&host).exam_log().is_some());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_window_cannot_be_closed_during_an_exam() {
    let dir = folder("close");
    let data = dir.join("data");
    let host = Mutex::new(Host::with_exam(Some(data.clone()), true));
    start_exam(&host).unwrap();
    run(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
    run(&host, "autosave", json!({})).unwrap();
    let chooser = Chooser::new(Some(dir.join("x.skcas")), || {});
    for save in [false, true] {
        assert!(rpc::prepare_close(&host, save, &chooser).is_err(), "save = {save}");
    }
    assert_eq!(lock(&host).exam_status().counts.close_attempts, 2);
    // Sikkerhetskopien er ikke forkastet.
    assert!(Host::with_exam(Some(data), true).recoverable().is_some());
    let _ = fs::remove_dir_all(dir);
}

/// Reglene grensesnittet får, er de motoren håndhever.
#[test]
fn the_rules_in_the_status_are_the_ones_that_are_enforced() {
    let dir = folder("rules");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    let status = || run(&host, "exam_status", json!({})).unwrap();
    let free = json!({ "readFiles": true, "storedText": true, "close": true, "guardPaste": false });
    assert_eq!(status()["rules"], free);
    for block_paste in [false, true] {
        let started = start_exam_with(&host, block_paste).unwrap();
        let rules = json!({
            "readFiles": false, "storedText": false, "close": false, "guardPaste": block_paste,
        });
        assert_eq!(started["rules"], rules);
        let chooser = Chooser::new(None, || {});
        assert!(rpc::call_file(&host, "open", json!({}), &chooser).is_err());
        assert!(rpc::prepare_close(&host, false, &chooser).is_err());
        assert_eq!(run(&host, "recent_files", json!({})).unwrap(), json!([]));
        assert_eq!(run(&host, "customtool_list", json!({})).unwrap()["libraryHidden"], true);
        // Den forrige loggen tilbys ikke mens en ny eksamen pågår.
        assert_eq!(status()["log"], false);
        run(&host, "exam_end", json!({})).unwrap();
        assert_eq!(status()["rules"], free);
        assert_eq!(status()["log"], true);
    }
    let _ = fs::remove_dir_all(dir);
}

// Dokumentet byttes mens filvelgeren står.

#[test]
fn a_document_replaced_behind_the_dialog_is_not_written() {
    let dir = folder("replaced");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    for (command, args, file) in
        [("save", json!({}), "a.skcas"), ("sheet_export_csv", json!({}), "a.csv")]
    {
        run(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
        let file = dir.join(file);
        let chooser = Chooser::new(Some(file.clone()), || {
            run(&host, "new_document", json!({})).unwrap();
        });
        let result = rpc::call_file(&host, command, args, &chooser);
        assert!(result.is_err(), "{command}: {result:?}");
        assert!(!file.exists(), "{command} skrev et annet dokument");
    }
    let csv = dir.join("inn.csv");
    fs::write(&csv, "fremmed;1\n").unwrap();
    let chooser = Chooser::new(Some(csv), || {
        run(&host, "new_document", json!({})).unwrap();
    });
    assert!(rpc::call_file(&host, "sheet_import_csv", json!({ "cell": "A1" }), &chooser).is_err());
    assert!(!a1(&host).contains("fremmed"));
    let _ = fs::remove_dir_all(dir);
}

// Animasjonsjobber og bytte av dokument.

#[test]
fn an_animation_job_does_not_outlive_its_document() {
    let dir = folder("animation");
    let host = Mutex::new(Host::with_exam(Some(dir.join("data")), true));
    let saved = dir.join("annet.skcas");
    rpc::call_file(&host, "save", json!({}), &Chooser::new(Some(saved), || {})).unwrap();
    let path = run(&host, "recent_files", json!({})).unwrap()[0]["path"].clone();
    for replace in ["new_document", "open"] {
        let made = run(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
        let viewport = json!({ "xmin": -5.0, "xmax": 5.0, "ymin": -5.0, "ymax": 5.0,
                               "widthPx": 200.0, "heightPx": 200.0 });
        let request = json!({ "view": "graphics", "viewport": viewport,
                              "object": made["object"]["id"], "from": 0.0, "to": 1.0,
                              "frames": 600, "fps": 10.0, "width": 400, "height": 400,
                              "format": "gif" });
        run(&host, "anim_start", json!({ "request": request })).unwrap();
        if replace == "open" {
            let chooser = Chooser::new(None, || {});
            rpc::call_file(&host, "open", json!({ "path": path }), &chooser).unwrap();
        } else {
            run(&host, "new_document", json!({})).unwrap();
        }
        assert!(run(&host, "anim_step", json!({})).is_err(), "{replace}");
    }
    let _ = fs::remove_dir_all(dir);
}

// Sikkerhetskopien når appen avsluttes.

#[test]
fn discarded_changes_are_not_backed_up_again_on_the_way_out() {
    let dir = folder("discard");
    let data = dir.join("data");
    let host = Mutex::new(Host::with_exam(Some(data.clone()), true));
    run(&host, "eval_input", json!({ "text": "a = 1" })).unwrap();
    run(&host, "autosave", json!({})).unwrap();
    rpc::prepare_close(&host, false, &Chooser::new(None, || {})).unwrap();
    // Skallet tar en siste sikkerhetskopi når prosessen avsluttes.
    run(&host, "autosave", json!({})).unwrap();
    assert!(Host::with_exam(Some(data), true).recoverable().is_none());
    let _ = fs::remove_dir_all(dir);
}
