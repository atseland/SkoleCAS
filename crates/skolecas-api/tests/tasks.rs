//! Oppgavene i et dokument (B9, P1 og P2): hver har sitt eget innhold, sin angring og sine navn,
//! og alt følger med gjennom lagring, åpning og sikkerhetskopi.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::Host;
use skolecas_api::rpc::call;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-tasks-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rpc(host: &mut Host, command: &str, args: Value) -> Value {
    call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e:?}"))
}

fn refused(host: &mut Host, command: &str, args: Value) -> String {
    call(host, command, args).expect_err(command).code
}

fn list(host: &mut Host) -> Value {
    rpc(host, "task_list", json!({}))
}

fn names(host: &mut Host) -> Vec<String> {
    let tasks = list(host)["tasks"].as_array().unwrap().clone();
    tasks.iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
}

fn id_of(host: &mut Host, name: &str) -> u64 {
    let tasks = list(host)["tasks"].as_array().unwrap().clone();
    tasks.iter().find(|t| t["name"] == name).unwrap()["id"].as_u64().unwrap()
}

fn select(host: &mut Host, name: &str) {
    let id = id_of(host, name);
    rpc(host, "task_select", json!({ "id": id }));
}

/// Teksten til objektet `name` i den valgte oppgaven.
fn text(host: &Host, name: &str) -> Option<String> {
    host.session.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).map(|o| o.text)
}

fn cell(host: &mut Host, address: &str) -> Value {
    rpc(host, "sheet_cell", json!({ "cell": address }))["input"].clone()
}

fn python(host: &mut Host) -> Value {
    rpc(host, "python_code", json!({}))["text"].clone()
}

/// To oppgaver med hver sin f, sitt regneark og sin Python.
fn two_tasks(host: &mut Host) {
    rpc(host, "eval_input", json!({ "text": "f(x) = x^2" }));
    rpc(host, "sheet_set", json!({ "cell": "A1", "text": "1" }));
    rpc(host, "python_set_code", json!({ "text": "print(1)" }));
    rpc(host, "task_add", json!({}));
    rpc(host, "eval_input", json!({ "text": "f(x) = x + 1" }));
    rpc(host, "sheet_set", json!({ "cell": "A1", "text": "2" }));
    rpc(host, "python_set_code", json!({ "text": "print(2)" }));
}

/// Det `two_tasks` laget, finnes i `host`, uansett hvilken oppgave som er valgt.
fn assert_two_tasks(host: &mut Host) {
    assert_eq!(names(host), ["Oppgave 1", "Oppgave 2"]);
    select(host, "Oppgave 1");
    assert_eq!(text(host, "f").as_deref(), Some("f(x) = x^2"));
    assert_eq!(cell(host, "A1"), "1");
    assert_eq!(python(host), "print(1)");
    select(host, "Oppgave 2");
    assert_eq!(text(host, "f").as_deref(), Some("f(x) = x + 1"));
    assert_eq!(cell(host, "A1"), "2");
    assert_eq!(python(host), "print(2)");
}

#[test]
fn a_new_document_has_one_task_named_on_the_users_language() {
    let mut host = Host::new(None);
    let tasks = list(&mut host);
    assert_eq!(tasks["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(tasks["tasks"][0]["name"], "Oppgave 1");
    assert_eq!(tasks["tasks"][0]["empty"], true);
    assert_eq!(tasks["active"], tasks["tasks"][0]["id"]);
    assert_eq!(tasks["restorable"], Value::Null);
    assert!(!host.dirty());
    // Snapshot gir fanene med.
    assert_eq!(rpc(&mut host, "ui_snapshot", json!({}))["tasks"], tasks);
}

#[test]
fn each_task_has_its_own_names_sheet_python_and_undo() {
    let mut host = Host::new(None);
    two_tasks(&mut host);
    assert_two_tasks(&mut host);
    // Angring virker bare i den valgte oppgaven.
    // Python-programmet er ikke et angresteg; regnearket og f er det.
    select(&mut host, "Oppgave 2");
    assert!(host.session.undo());
    assert!(host.session.undo());
    assert_eq!(text(&host, "f"), None);
    assert_eq!(cell(&mut host, "A1"), "");
    select(&mut host, "Oppgave 1");
    assert_eq!(text(&host, "f").as_deref(), Some("f(x) = x^2"));
    assert!(host.document_state().can_undo);
    // Gjøre om etter et bytte fram og tilbake.
    select(&mut host, "Oppgave 2");
    assert!(host.session.redo());
    assert_eq!(text(&host, "f").as_deref(), Some("f(x) = x + 1"));
}

#[test]
fn selecting_a_task_gives_a_new_document_generation_but_keeps_the_whole_document() {
    let mut host = Host::new(None);
    let first = host.document_state().document_generation;
    rpc(&mut host, "task_add", json!({}));
    let second = host.document_state().document_generation;
    assert_ne!(first, second, "grensesnittet bygger arbeidsflaten på nytt");
    select(&mut host, "Oppgave 1");
    assert_eq!(host.document_state().document_generation, first);
}

#[test]
fn tasks_survive_saving_and_opening() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    two_tasks(&mut host);
    assert!(host.dirty());
    let path = dir.join("to.skcas");
    host.save_to(path.clone()).unwrap();
    assert!(!host.dirty());
    let saved = skolecas_doc::load(&path).unwrap();
    assert_eq!(saved.tasks.len(), 2);
    assert_eq!(saved.format.major, 3);

    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert!(!other.dirty());
    assert_eq!(list(&mut other)["active"], list(&mut other)["tasks"][0]["id"]);
    assert_two_tasks(&mut other);
    // Å velge en annen oppgave er ingen endring.
    assert!(!other.dirty());
}

#[test]
fn the_backup_restores_every_task() {
    let dir = TempDir::new();
    let data = dir.join("data");
    let mut host = Host::new(Some(data.clone()));
    two_tasks(&mut host);
    host.autosave().unwrap();
    let mut again = Host::new(Some(data));
    assert!(again.recoverable().is_some());
    again.recover(true).unwrap();
    assert!(again.dirty() && again.path().is_none());
    assert_two_tasks(&mut again);
}

#[test]
fn a_file_in_format_2_is_refused_with_a_message() {
    let old = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/format_2_0.skcas");
    let mut host = Host::new(None);
    rpc(&mut host, "eval_input", json!({ "text": "a = 1" }));
    let error = host.open(old).unwrap_err();
    assert!(format!("{error:?}").contains("file.formatTooOld"), "{error:?}");
    assert!(error.to_string().contains("leses ikke lenger"), "{error}");
    // Det åpne dokumentet er urørt.
    assert_eq!(text(&host, "a").as_deref(), Some("a = 1"));
}

#[test]
fn a_deleted_task_can_be_restored_and_the_last_cannot_be_deleted() {
    let mut host = Host::new(None);
    two_tasks(&mut host);
    let second = id_of(&mut host, "Oppgave 2");
    assert_eq!(list(&mut host)["tasks"][1]["empty"], false);
    let after = rpc(&mut host, "task_delete", json!({ "id": second }));
    assert_eq!(after["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(after["restorable"], "Oppgave 2");
    // Naboen er valgt.
    assert_eq!(text(&host, "f").as_deref(), Some("f(x) = x^2"));
    let only = id_of(&mut host, "Oppgave 1");
    assert_eq!(refused(&mut host, "task_delete", json!({ "id": only })), "task.last");
    rpc(&mut host, "task_restore", json!({}));
    assert_two_tasks(&mut host);
    assert_eq!(refused(&mut host, "task_restore", json!({})), "task.nothingDeleted");
    // Et dokument som byttes ut, tar den slettede med seg.
    let id = id_of(&mut host, "Oppgave 2");
    rpc(&mut host, "task_delete", json!({ "id": id }));
    host.new_document().unwrap();
    assert_eq!(list(&mut host)["restorable"], Value::Null);
}

#[test]
fn rename_and_move_change_the_list_and_make_it_unsaved() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    two_tasks(&mut host);
    host.save_to(dir.join("a.skcas")).unwrap();
    let first = id_of(&mut host, "Oppgave 1");
    rpc(&mut host, "task_rename", json!({ "id": first, "name": "  1a  " }));
    assert_eq!(names(&mut host), ["1a", "Oppgave 2"]);
    assert!(host.dirty());
    assert_eq!(
        refused(&mut host, "task_rename", json!({ "id": first, "name": " " })),
        "task.emptyName"
    );
    let long = "x".repeat(101);
    assert_eq!(
        refused(&mut host, "task_rename", json!({ "id": first, "name": long })),
        "task.nameTooLong"
    );
    rpc(&mut host, "task_move", json!({ "id": first, "to": 5 }));
    assert_eq!(names(&mut host), ["Oppgave 2", "1a"]);
    assert_eq!(refused(&mut host, "task_select", json!({ "id": 999 })), "task.notFound");
    // En ny oppgave får første ledige standardnavn og legges etter den valgte.
    select(&mut host, "Oppgave 2");
    rpc(&mut host, "task_add", json!({}));
    assert_eq!(names(&mut host), ["Oppgave 2", "Oppgave 3", "1a"]);
}

#[test]
fn a_new_task_continues_the_number_at_the_end_of_the_selected_tasks_name() {
    let mut host = Host::new(None);
    let first = id_of(&mut host, "Oppgave 1");
    let add_after = |host: &mut Host, name: &str| {
        let id = id_of(host, "Oppgave 1");
        rpc(host, "task_rename", json!({ "id": id, "name": name }));
        rpc(host, "task_add", json!({}));
        let added = list(host)["tasks"][1]["name"].as_str().unwrap().to_owned();
        let added_id = id_of(host, &added);
        rpc(host, "task_delete", json!({ "id": added_id }));
        rpc(host, "task_rename", json!({ "id": id, "name": "Oppgave 1" }));
        added
    };
    assert_eq!(add_after(&mut host, "Oppgave 3"), "Oppgave 4");
    assert_eq!(add_after(&mut host, "3.22"), "3.23");
    assert_eq!(add_after(&mut host, "3.9"), "3.10");
    assert_eq!(add_after(&mut host, "Oppgave 09"), "Oppgave 10");
    assert_eq!(add_after(&mut host, "Innlevering 1"), "Innlevering 2");
    // Uten tall til slutt: «Oppgave n» som før.
    assert_eq!(add_after(&mut host, "Geometri"), "Oppgave 2");
    // For stort tall eller for langt navn: også som før.
    assert_eq!(add_after(&mut host, "99999999999999999999999"), "Oppgave 2");
    assert_eq!(add_after(&mut host, &format!("{}9", "x".repeat(99))), "Oppgave 2");
    // Navnet er unikt: er det neste tatt, prøves det etter.
    rpc(&mut host, "task_rename", json!({ "id": first, "name": "5" }));
    rpc(&mut host, "task_add", json!({ "name": "6" }));
    select(&mut host, "5");
    rpc(&mut host, "task_add", json!({}));
    assert_eq!(names(&mut host), ["5", "7", "6"]);
}

#[test]
fn settings_are_shared_by_every_task() {
    let mut host = Host::new(None);
    rpc(&mut host, "task_add", json!({}));
    let mut settings = serde_json::to_value(host.session.settings()).unwrap();
    settings["angleUnit"] = json!("radians");
    rpc(&mut host, "set_settings", json!({ "settings": settings }));
    select(&mut host, "Oppgave 1");
    let shared = serde_json::to_value(host.session.settings()).unwrap();
    assert_eq!(shared["angleUnit"], "radians");
}

#[test]
fn a_task_command_ignores_the_surface_argument() {
    let mut host = Host::new(None);
    let reply = rpc(&mut host, "task_add", json!({ "surface": "space" }));
    assert_eq!(reply["tasks"].as_array().unwrap().len(), 2);
}

#[test]
fn a_call_sent_from_another_task_is_refused() {
    let mut host = Host::new(None);
    let first = list(&mut host)["active"].as_u64().unwrap();
    rpc(&mut host, "python_set_code", json!({ "text": "print(1)", "task": first }));
    let second = rpc(&mut host, "task_add", json!({}))["active"].as_u64().unwrap();
    // Et kall som var underveis fra oppgave 1 da oppgave 2 ble valgt, treffer ikke oppgave 2.
    let stale = json!({ "text": "print(9)", "task": first });
    assert_eq!(refused(&mut host, "python_set_code", stale), "task.notActive");
    let stale = json!({ "text": "a = 9", "task": first });
    assert_eq!(refused(&mut host, "eval_input", stale), "task.notActive");
    assert_eq!(python(&mut host), "");
    assert_eq!(text(&host, "a"), None);
    // Fra den valgte og uten `task` virker kallet.
    rpc(&mut host, "python_set_code", json!({ "text": "print(2)", "task": second }));
    rpc(&mut host, "eval_input", json!({ "text": "b = 2" }));
    // En ukjent id er heller ikke den valgte.
    assert_eq!(
        refused(&mut host, "eval_input", json!({ "text": "c = 3", "task": 0 })),
        "task.notActive"
    );
    // Kommandoene som velger oppgave eller henter den valgte, sjekkes ikke.
    rpc(&mut host, "ui_snapshot", json!({ "task": first }));
    rpc(&mut host, "exam_status", json!({ "task": first }));
    rpc(&mut host, "task_select", json!({ "id": first, "task": second }));
    assert_eq!(python(&mut host), "print(1)");
    // Også en slettet oppgave er en annen enn den valgte.
    rpc(&mut host, "task_delete", json!({ "id": second }));
    let stale = json!({ "text": "print(9)", "task": second });
    assert_eq!(refused(&mut host, "python_set_code", stale), "task.notActive");
    assert_eq!(python(&mut host), "print(1)");
}

#[test]
fn a_call_sent_from_a_replaced_document_is_refused() {
    let mut host = Host::new(None);
    let old = list(&mut host)["active"].as_u64().unwrap();
    rpc(&mut host, "new_document", json!({ "task": old }));
    // Et svar som var underveis fra forrige dokument, havner ikke i det nye.
    let late = json!({ "letter": "a", "text": "gammelt", "task": old });
    assert_eq!(refused(&mut host, "answer_set", late), "task.notActive");
    let late = json!({ "text": "a = 1", "task": old });
    assert_eq!(refused(&mut host, "eval_input", late), "task.notActive");
    assert_eq!(text(&host, "a"), None);
    // Det grensesnittet gjør rett etter byttet, virker med den gamle id-en.
    let fresh = rpc(&mut host, "task_list", json!({ "task": old }))["active"].as_u64().unwrap();
    rpc(&mut host, "ui_snapshot", json!({ "task": old }));
    rpc(&mut host, "eval_input", json!({ "text": "b = 2", "task": fresh }));
}

#[test]
fn task_ids_are_never_reused_by_a_later_document() {
    let mut host = Host::new(None);
    let old = list(&mut host)["active"].as_u64().unwrap();
    host.new_document().unwrap();
    rpc(&mut host, "task_add", json!({}));
    let ids: Vec<u64> = list(&mut host)["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_u64().unwrap())
        .collect();
    assert!(!ids.contains(&old), "{ids:?}");
}

#[test]
fn a_task_with_only_panel_settings_is_not_empty() {
    let mut host = Host::new(None);
    rpc(&mut host, "task_add", json!({}));
    assert_eq!(list(&mut host)["tasks"][1]["empty"], true);
    let mut probability = host.session.probability_settings();
    probability.cumulative = true;
    host.session.set_probability_settings(&probability).unwrap();
    assert_eq!(list(&mut host)["tasks"][1]["empty"], false, "sannsynlighetspanelet");
}

#[test]
fn a_new_task_belongs_to_the_documents_file() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let path = dir.join("a.skcas");
    host.save_to(path.clone()).unwrap();
    rpc(&mut host, "task_add", json!({}));
    // «Lagre» skal ikke spørre etter en fil fordi den nye oppgaven er valgt.
    assert_eq!(host.path(), Some(path.as_path()));
    assert_eq!(host.document_state().name.as_deref(), Some("a"));
    assert!(host.dirty(), "listen er endret");
}

#[test]
fn new_defaults_do_not_split_the_settings_between_tasks() {
    let mut host = Host::new(None);
    rpc(&mut host, "eval_input", json!({ "text": "a = 1" }));
    rpc(&mut host, "task_add", json!({}));
    let before = host.session.settings().angle_unit;
    let mut app = host.app_settings();
    app.defaults.angle_unit = match before {
        skolecas_doc::AngleUnit::Degrees => skolecas_doc::AngleUnit::Radians,
        _ => skolecas_doc::AngleUnit::Degrees,
    };
    host.set_app_settings(app).unwrap();
    assert_eq!(host.session.settings().angle_unit, before, "den tomme oppgaven");
    select(&mut host, "Oppgave 1");
    assert_eq!(host.session.settings().angle_unit, before, "oppgaven med innhold");
}

#[test]
fn restoring_a_task_respects_the_limit_and_keeps_it_restorable() {
    let mut host = Host::new(None);
    rpc(&mut host, "task_add", json!({}));
    let second = id_of(&mut host, "Oppgave 2");
    rpc(&mut host, "task_delete", json!({ "id": second }));
    while list(&mut host)["tasks"].as_array().unwrap().len() < skolecas_doc::MAX_TASKS {
        rpc(&mut host, "task_add", json!({ "name": "x" }));
    }
    assert_eq!(refused(&mut host, "task_restore", json!({})), "task.tooMany");
    assert_eq!(list(&mut host)["restorable"], "Oppgave 2");
}

#[test]
fn a_new_document_has_timestamps() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let path = dir.join("t.skcas");
    host.save_to(path.clone()).unwrap();
    let saved = skolecas_doc::load(&path).unwrap();
    assert!(saved.metadata.created > 0);
    assert!(saved.metadata.created <= saved.metadata.modified);
}
