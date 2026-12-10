//! Deloppgavemerker i CAS (B9 fase 2, `docs/besvarelse.md` P3): `b)` alene på en rad lagres som
//! inndata, vises som overskrift uten svar, og samler radene under seg til neste merke.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{
    CasMode, CasResult, CasRowDto, Host, Session, Subtask, SubtaskRow, SurfaceKind,
};

use SurfaceKind::{Plane, Space};

/// Rad `text` sist på den valgte flaten.
fn put_as(s: &mut Session, text: &str, mode: CasMode) -> CasRowDto {
    let n = s.cas_rows().len() + 1;
    match s.cas_eval(n, text, mode) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

fn put(s: &mut Session, text: &str) -> CasRowDto {
    put_as(s, text, CasMode::Exact)
}

fn note(row: &CasRowDto) -> Option<(&str, Value)> {
    row.note.as_ref().map(|n| (n.code.as_str(), serde_json::to_value(&n.params).unwrap()))
}

#[test]
fn a_marker_is_stored_as_input_and_has_no_answer() {
    let mut s = Session::new();
    let row = put(&mut s, "b)");
    assert_eq!(row.subtask.as_deref(), Some("b"));
    assert_eq!(row.input, "b)");
    assert!(row.error.is_none(), "{:?}", row.error);
    assert!(row.output.is_none() && row.result.is_empty());
    assert!(!row.shown && row.defines.is_none());
    // Store bokstaver og mellomrom godtas, og knappene (Løs …) gjør ikke merket til en feil.
    assert_eq!(put(&mut s, " C) ").subtask.as_deref(), Some("c"));
    assert_eq!(put_as(&mut s, "d)", CasMode::Solve).subtask.as_deref(), Some("d"));
    // Radene rundt regnes som før, og nummereringen teller merkene med.
    let f = put(&mut s, "f(x) := x^2");
    assert_eq!(f.row, 4);
    assert!(f.error.is_none() && f.subtask.is_none());
    assert_eq!(put(&mut s, "$4").row, 5);
    assert!(s.cas_rows().iter().all(|r| r.error.is_none()));
    // Ugyldige former er fortsatt uttrykk.
    let n = s.cas_rows().len() + 1;
    assert!(matches!(s.cas_eval(n, "ab)", CasMode::Exact), CasResult::Error { .. }));
}

#[test]
fn the_same_letter_twice_in_one_log_gives_a_message_on_the_second() {
    let mut s = Session::new();
    put(&mut s, "a)");
    put(&mut s, "x + 1");
    put(&mut s, "b)");
    put(&mut s, "A)");
    let rows = s.cas_rows();
    assert_eq!(note(&rows[0]), None);
    assert_eq!(note(&rows[2]), None);
    let (code, params) = note(&rows[3]).expect("melding");
    assert_eq!(code, "cas.subtaskAgain");
    assert_eq!(params["letter"], "a");
    assert_eq!(params["row"], "1");
    assert!(rows[3].error.is_none(), "ingen feilrad");
    // I den andre loggen er bokstaven ikke brukt.
    s.set_surface(Space);
    assert_eq!(note(&put(&mut s, "a)")), None);
}

#[test]
fn a_row_with_an_object_turned_into_a_marker_lets_the_object_go_and_undo_brings_it_back() {
    let mut s = Session::new();
    put(&mut s, "A := (1, 2)");
    assert!(s.objects().iter().any(|o| o.name.as_deref() == Some("A")));
    let CasResult::Ok { row } = s.cas_eval(1, "a)", CasMode::Exact) else { panic!("merket") };
    assert_eq!(row.subtask.as_deref(), Some("a"));
    assert!(!s.objects().iter().any(|o| o.name.as_deref() == Some("A")), "{:?}", s.objects());
    assert!(s.undo());
    assert_eq!(s.cas_rows()[0].input, "A := (1, 2)");
    assert!(s.objects().iter().any(|o| o.name.as_deref() == Some("A")));
    assert!(s.redo());
    assert_eq!(s.cas_rows()[0].subtask.as_deref(), Some("a"));
}

/// Review F1: motoren velger bokstaven og legger merket nederst, også rett etter gjør om, når
/// grensesnittet ennå ikke har fått de gjenopprettede radene.
#[test]
fn adding_a_subtask_appends_the_next_letter_after_redo() {
    let mut s = Session::new();
    put(&mut s, "x + 1");
    let added = |s: &mut Session| match s.cas_add_subtask() {
        CasResult::Ok { row } => (row.row, row.input),
        CasResult::Error { error, .. } => panic!("{error:?}"),
    };
    assert_eq!(added(&mut s), (2, "a)".to_owned()));
    assert!(s.undo());
    assert!(s.redo());
    assert_eq!(added(&mut s), (3, "b)".to_owned()));
    assert_eq!(inputs(&s), ["x + 1", "a)", "b)"]);
    // Gjennom rpc, uten radnummer.
    let mut host = Host::new(None);
    let reply = call(&mut host, "cas_add_subtask", json!({})).unwrap();
    assert_eq!(reply["row"]["input"], "a)", "{reply}");
    for _ in 1..26 {
        call(&mut host, "cas_add_subtask", json!({})).unwrap();
    }
    assert!(matches!(host.session.cas_add_subtask(), CasResult::Error { .. }), "z) er siste");
}

fn object(s: &Session, name: &str) -> Vec<skolecas_api::ObjectDto> {
    s.objects().into_iter().filter(|o| o.name.as_deref() == Some(name)).collect()
}

/// Review F2: en definisjon andre bygger på, skrevet om til et merke og tilbake, tar objektet
/// sitt igjen i stedet for å bli nektet fordi det skjulte objektet har navnet.
#[test]
fn a_definition_others_build_on_comes_back_after_being_a_marker() {
    let mut s = Session::new();
    put(&mut s, "A := (1, 2)");
    put(&mut s, "B := A + (1, 0)");
    let CasResult::Ok { row } = s.cas_eval(1, "a)", CasMode::Exact) else { panic!("merket") };
    assert_eq!(row.subtask.as_deref(), Some("a"));
    let a = object(&s, "A");
    assert!(a.len() == 1 && !a[0].visible, "A står skjult fordi B bygger på det: {a:?}");
    let CasResult::Ok { row } = s.cas_eval(1, "A := (3, 4)", CasMode::Exact) else {
        panic!("tilbake til definisjonen")
    };
    assert!(row.error.is_none() && row.shown, "{row:?}");
    let a = object(&s, "A");
    assert_eq!(a.len(), 1, "ett A: {:?}", s.objects());
    assert!(a[0].visible && a[0].text.contains("(3, 4)"), "{a:?}");
    let b = &object(&s, "B")[0];
    assert_eq!(b.decimal_value.as_ref().map(|v| v.text.as_str()), Some("(4, 4)"), "B følger A");
    assert!(s.undo());
    assert_eq!(s.cas_rows()[0].subtask.as_deref(), Some("a"));
    assert!(!object(&s, "A")[0].visible);
    // Overskriften slettes uten det A bærer.
    assert!(s.cas_delete(1));
    assert_eq!(object(&s, "B").len(), 1, "{:?}", s.objects());
}

/// Som over, med `A = (1, 2)`, og koblingen følger med når fila lagres og åpnes.
#[test]
fn a_parked_definition_survives_saving_and_opening() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    put(&mut host.session, "A = (1, 2)");
    put(&mut host.session, "B = A + (1, 0)");
    let CasResult::Ok { .. } = host.session.cas_eval(1, "a)", CasMode::Exact) else { panic!() };
    let path = dir.0.join("parkert.skcas");
    host.save_to(path.clone()).unwrap();
    let mut other = Host::new(None);
    other.open(path).unwrap();
    let s = &mut other.session;
    assert_eq!(s.cas_rows()[0].subtask.as_deref(), Some("a"));
    let CasResult::Ok { row } = s.cas_eval(1, "A = (3, 4)", CasMode::Exact) else {
        panic!("tilbake til definisjonen")
    };
    assert!(row.error.is_none() && row.shown, "{row:?}");
    let a = object(s, "A");
    assert!(a.len() == 1 && a[0].visible, "{:?}", s.objects());
    let b = &object(s, "B")[0];
    assert_eq!(b.decimal_value.as_ref().map(|v| v.text.as_str()), Some("(4, 4)"), "B følger A");
}

/// Review F3: en rad med én løsning (`Skjæring(c, l, 1)`) som blir et merke, tar ikke med seg
/// den andre løsningen, som en annen rad eier.
#[test]
fn a_marker_takes_only_its_own_intersection_point() {
    let mut s = Session::new();
    put(&mut s, "c := Sirkel((0, 0), 2)");
    put(&mut s, "l := Linje((-3, 0), (3, 0))");
    put(&mut s, "Skjæring(c, l)");
    let before = s.objects().len();
    put(&mut s, "G := Skjæring(c, l, 1)");
    assert_eq!(s.objects().len(), before + 1);
    let CasResult::Ok { .. } = s.cas_eval(4, "a)", CasMode::Exact) else { panic!("merket") };
    assert_eq!(s.objects().len(), before, "bare G går: {:?}", s.objects());
}

/// Review F5: overskriften `A)` bygger ikke på punktet A, så «Flytt til 3D» står.
#[test]
fn a_marker_does_not_count_as_using_a_name() {
    let mut s = Session::new();
    put(&mut s, "A = (1, 2, 3)");
    assert!(s.cas_rows()[0].offer.is_some());
    put(&mut s, "A)");
    assert_eq!(s.cas_rows()[0].offer, Some(skolecas_api::RowOfferDto::MoveToSpace));
}

fn inputs(s: &Session) -> Vec<String> {
    s.cas_rows().into_iter().map(|r| r.input).collect()
}

#[test]
fn deleting_renaming_and_removing_rows_leave_the_marker_alone() {
    let mut s = Session::new();
    for text in ["A := (1, 2)", "a)", "x + 1", "$3 + 1"] {
        put(&mut s, text);
    }
    // Rad 1 slettes: merket rykker opp, og `$3` blir `$2`.
    assert!(s.cas_delete(1));
    assert_eq!(inputs(&s), ["a)", "x + 1", "$2 + 1"]);
    assert_eq!(s.subtasks().groups[0].rows, rows(Plane, &[2, 3]));
    // Et objekt som heter a, får nytt navn og slettes uten at merket `a)` røres.
    put(&mut s, "a := (3, 4)");
    let id = s.objects().iter().find(|o| o.name.as_deref() == Some("a")).expect("a").id;
    let patch = skolecas_api::ObjectPatch { name: Some("b".into()), ..Default::default() };
    assert!(matches!(s.update_objects(&[id], &patch), skolecas_api::InputResult::Ok { .. }));
    assert_eq!(inputs(&s), ["a)", "x + 1", "$2 + 1", "b := (3, 4)"]);
    assert!(s.delete_object(id));
    assert_eq!(inputs(&s)[..3], ["a)", "x + 1", "$2 + 1"]);
    assert_eq!(s.cas_rows()[0].subtask.as_deref(), Some("a"));
    // Merket selv kan slettes som en vanlig rad.
    assert!(s.cas_delete(1));
    assert_eq!(inputs(&s)[..2], ["x + 1", "$1 + 1"]);
    assert!(s.subtasks().groups.iter().all(|g| g.letter.is_none()));
}

fn rows(surface: SurfaceKind, numbers: &[usize]) -> Vec<SubtaskRow> {
    numbers.iter().map(|&row| SubtaskRow { surface, row }).collect()
}

/// Oppgaven fra skissen: rader før første merke, b) to ganger i 2D og b) i 3D.
fn sketch(s: &mut Session) {
    for text in ["k := 5", "a)", "x^2 - 4x + 3", "b)", "2x - 4", "b)", "1 + 1"] {
        put(s, text);
    }
    s.set_surface(Space);
    for text in ["1 + 2", "b)", "3 + 4"] {
        put(s, text);
    }
    s.set_surface(Plane);
}

fn assert_sketch(groups: &[Subtask]) {
    let letters: Vec<_> = groups.iter().map(|g| g.letter.as_deref()).collect();
    assert_eq!(letters, [None, Some("a"), Some("b")]);
    let mut first = rows(Plane, &[1]);
    first.extend(rows(Space, &[1]));
    assert_eq!(groups[0].rows, first);
    assert_eq!(groups[1].rows, rows(Plane, &[3]));
    let mut b = rows(Plane, &[5, 7]);
    b.extend(rows(Space, &[3]));
    assert_eq!(groups[2].rows, b, "2D-radene først, så 3D");
}

#[test]
fn the_rows_are_grouped_by_letter_across_both_surfaces() {
    let mut s = Session::new();
    assert!(s.subtasks().groups.is_empty());
    assert_eq!(s.subtasks().next.as_deref(), Some("a"));
    sketch(&mut s);
    let subtasks = s.subtasks();
    assert_sketch(&subtasks.groups);
    assert_eq!(subtasks.next.as_deref(), Some("c"));
    // Etter z er det ingen flere.
    put(&mut s, "z)");
    assert_eq!(s.subtasks().next, None);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("skolecas-subtasks-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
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

/// Skissen i oppgave 1 og bare `a)` i oppgave 2.
fn two_tasks(host: &mut Host) {
    sketch(&mut host.session);
    rpc(host, "task_add", json!({}));
    put(&mut host.session, "a)");
}

fn assert_two_tasks(host: &mut Host) {
    let tasks = rpc(host, "task_list", json!({}));
    let first = tasks["tasks"][0]["id"].clone();
    let second = tasks["tasks"][1]["id"].clone();
    rpc(host, "task_select", json!({ "id": first }));
    assert_sketch(&host.session.subtasks().groups);
    assert_eq!(host.session.cas_rows()[3].subtask.as_deref(), Some("b"));
    let snapshot = rpc(host, "ui_snapshot", json!({}));
    assert_eq!(snapshot["subtasks"]["next"], "c");
    rpc(host, "task_select", json!({ "id": second }));
    assert_eq!(rpc(host, "ui_snapshot", json!({}))["subtasks"]["next"], "b");
}

#[test]
fn markers_follow_task_switches_saving_opening_and_the_backup() {
    let dir = TempDir::new();
    let data = dir.0.join("data");
    let mut host = Host::new(Some(data.clone()));
    two_tasks(&mut host);
    assert_two_tasks(&mut host);

    // Sikkerhetskopien tas av et ulagret dokument.
    host.autosave().unwrap();
    let mut again = Host::new(Some(data));
    again.recover(true).unwrap();
    assert_two_tasks(&mut again);

    let path = dir.0.join("merker.skcas");
    host.save_to(path.clone()).unwrap();
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert_two_tasks(&mut other);
}
