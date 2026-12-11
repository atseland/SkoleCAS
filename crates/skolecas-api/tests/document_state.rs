//! Dokumenttilstand, utklipp, angring av beskjeder og flyt (fiksbølge R3c).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{CasMode, Host, InputResult, ObjectDto, Session};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skolecas-state-{}-{n}", std::process::id()));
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

fn run(host: &mut Host, command: &str, args: Value) -> Value {
    call(host, command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
}

fn input(host: &mut Host, text: &str) -> u64 {
    match host.session.eval_input(text) {
        InputResult::Ok { object } => object.id,
        other => panic!("{text}: {other:?}"),
    }
}

fn set(host: &mut Host, cell: &str, text: &str) {
    host.session.sheet_set(cell, text).unwrap();
}

fn copy(host: &mut Host, range: &str, cut: bool) -> String {
    run(host, "sheet_clip", json!({ "range": range, "cut": cut })).as_str().unwrap().to_owned()
}

fn paste(host: &mut Host, destination: &str, text: &str) {
    let reply = run(host, "sheet_paste_clip", json!({ "destination": destination, "text": text }));
    assert_eq!(reply["error"], Value::Null, "{reply}");
}

fn inputs(host: &Host, range: &str) -> String {
    host.session.sheet_copy(range, true).unwrap()
}

// Utklippet.

#[test]
fn pasting_gives_what_was_copied_even_when_the_source_has_changed() {
    let mut host = Host::new(None);
    set(&mut host, "A1", "1");
    set(&mut host, "B1", "=A1*10");
    host.session.sheet_bold("A1", true).unwrap();
    let text = copy(&mut host, "A1:B1", false);
    assert_eq!(text, "1\t10");
    set(&mut host, "A1", "99");
    set(&mut host, "B1", "annet");
    host.session.sheet_bold("A1", false).unwrap();
    paste(&mut host, "A3", &text);
    assert_eq!(inputs(&host, "A3:B3"), "1\t=A3*10");
    assert!(host.session.sheet_cell("A3").unwrap().bold, "formatet følger utklippet");
}

#[test]
fn the_clipboard_does_not_read_from_the_next_document() {
    let mut host = Host::new(None);
    set(&mut host, "A1", "1");
    set(&mut host, "B1", "=A1*10");
    let text = copy(&mut host, "A1:B1", false);
    host.new_document().unwrap();
    set(&mut host, "A1", "hemmelig");
    set(&mut host, "B1", "hemmelig");
    paste(&mut host, "A3", &text);
    assert_eq!(inputs(&host, "A3:B3"), "1\t=A3*10");
}

#[test]
fn a_copy_tiles_over_a_larger_destination() {
    let mut host = Host::new(None);
    set(&mut host, "A1", "2");
    set(&mut host, "B1", "=A1");
    let text = copy(&mut host, "B1", false);
    set(&mut host, "A2", "3");
    paste(&mut host, "B2:B3", &text);
    assert_eq!(inputs(&host, "B2:B3"), "=A2\n=A3");
}

#[test]
fn a_cut_is_pasted_with_its_formulas_unchanged() {
    let mut host = Host::new(None);
    set(&mut host, "B1", "=A1*10");
    host.session.sheet_bold("B1", true).unwrap();
    let text = copy(&mut host, "B1", true);
    assert_eq!(text, "=A1*10");
    host.session.sheet_clear("B1").unwrap();
    paste(&mut host, "C5", &text);
    assert_eq!(inputs(&host, "C5"), "=A1*10");
    assert!(host.session.sheet_cell("C5").unwrap().bold);
}

#[test]
fn text_from_elsewhere_is_pasted_as_text() {
    let mut host = Host::new(None);
    set(&mut host, "A1", "1");
    copy(&mut host, "A1", false);
    paste(&mut host, "C1:C2", "7\t8\r\n9\t10\r\n");
    assert_eq!(inputs(&host, "C1:D2"), "7\t8\n9\t10");
}

#[test]
fn moving_rows_forgets_the_copied_formulas() {
    let mut host = Host::new(None);
    set(&mut host, "A1", "1");
    set(&mut host, "B1", "=A1*10");
    let text = copy(&mut host, "B1", false);
    host.session.sheet_structure(true, false, 0, 1).unwrap();
    paste(&mut host, "D1", &text);
    assert_eq!(inputs(&host, "D1"), "10", "adressene i utklippet gjelder ikke lenger");
}

#[test]
fn starting_an_exam_empties_the_sheet_clipboard() {
    let dir = TempDir::new();
    let mut host = Host::with_exam(Some(dir.0.clone()), true);
    set(&mut host, "A1", "1");
    set(&mut host, "B1", "=A1+1");
    let text = copy(&mut host, "B1", false);
    host.start_exam(false, 0).unwrap();
    paste(&mut host, "A1", &text);
    assert_eq!(inputs(&host, "A1"), "2", "bare teksten, ikke formelen fra før eksamen");
}

#[test]
fn the_flow_commands_are_ordinary_work_during_an_exam() {
    let dir = TempDir::new();
    let mut host = Host::with_exam(Some(dir.0.clone()), true);
    host.start_exam(false, 0).unwrap();
    set(&mut host, "A1", "1");
    let text = copy(&mut host, "A1", false);
    paste(&mut host, "B1", &text);
    assert_eq!(run(&mut host, "stats_columns", json!({ "range": "A1:B1" })), json!([0, 1]));
    let a = input(&mut host, "A = (1, 1)");
    let step = json!({ "id": a, "delta": [1.0, 0.0, 0.0], "unitsPerPx": 0.01 });
    assert_eq!(run(&mut host, "nudge_point", step), json!(true));
    let report = run(&mut host, "delete_reporting", json!({ "id": a }));
    let undo = json!({ "revision": report["revision"] });
    assert_eq!(run(&mut host, "undo_at", undo), json!(true));
    assert_eq!(host.session.object(a).unwrap().text, "A = (2, 1)");
}

// Dokumentets nummer og innhold.

#[test]
fn the_document_state_tells_documents_and_contents_apart() {
    let mut host = Host::new(None);
    let state = |host: &mut Host| run(host, "document_state", json!({}));
    let first = state(&mut host);
    input(&mut host, "a = 1");
    let edited = state(&mut host);
    assert_eq!(edited["generation"], first["generation"]);
    assert_ne!(edited["revision"], first["revision"]);
    assert!(host.session.undo());
    assert_eq!(state(&mut host)["generation"], first["generation"]);
    host.new_document().unwrap();
    assert_ne!(state(&mut host)["generation"], first["generation"]);
}

// Beskjeder med «Angre».

#[test]
fn undoing_a_reported_step_does_nothing_once_something_else_has_happened() {
    let mut host = Host::new(None);
    input(&mut host, "a = 1");
    let at = host.session.document_state().revision;
    input(&mut host, "b = 2");
    assert_eq!(run(&mut host, "undo_at", json!({ "revision": at })), json!(false));
    assert_eq!(host.session.objects().len(), 2);
    let at = host.session.document_state().revision;
    assert_eq!(run(&mut host, "undo_at", json!({ "revision": at })), json!(true));
    assert_eq!(host.session.objects().len(), 1);
}

#[test]
fn deleting_a_point_tells_what_else_disappeared() {
    let mut host = Host::new(None);
    let a = input(&mut host, "A = (0, 0)");
    input(&mut host, "B = (2, 0)");
    input(&mut host, "s = Linjestykke(A, B)");
    input(&mut host, "M = Midtpunkt(s)");
    let report = run(&mut host, "delete_reporting", json!({ "id": a }));
    assert_eq!(report["name"], "A", "{report}");
    assert_eq!(report["dependents"], json!(["s", "M"]), "{report}");
    assert_eq!(report["revision"], json!(host.session.document_state().revision));
    assert_eq!(host.session.objects().len(), 1);
    assert_eq!(run(&mut host, "delete_reporting", json!({ "id": a })), Value::Null);
}

// Funksjoner uten verdier.

#[test]
fn a_function_without_values_says_so() {
    let mut s = Session::new();
    let mut undefined = |text: &str| match s.eval_input(text) {
        InputResult::Ok { object } => object.no_values,
        other => panic!("{text}: {other:?}"),
    };
    for text in ["h(x) = 1/0", "k(x) = sqrt(-x^2 - 1)"] {
        assert!(undefined(text), "{text}");
    }
    for text in [
        "f(x) = x^2",
        "g(x) = sqrt(x - 100)",
        "l(x) = ln(x)",
        "p(x) = 1/x",
        "q(x) = sqrt(1 - x^2)",
        "r(x) = ln(-x - 1000)",
        "a = 1/0",
    ] {
        assert!(!undefined(text), "{text}");
    }
}

#[test]
fn a_function_too_deep_to_calculate_says_so() {
    // Hvert ledd kaller det forrige, så kjeden blir dypere enn taket for dybde (64).
    let mut s = Session::new();
    let mut chain = vec![];
    for i in 1..=70 {
        let text = match i {
            1 => "a_1(x) = x + 1".to_string(),
            _ => format!("a_{i}(x) = a_{}(x) + 1", i - 1),
        };
        match s.eval_input(&text) {
            InputResult::Ok { object } => chain.push(object),
            other => panic!("{text}: {other:?}"),
        }
    }
    let flags = |f: &ObjectDto| (f.no_values, f.too_heavy);
    assert_eq!(flags(&chain[9]), (false, false), "a_10 har verdier");
    assert_eq!(flags(&chain[69]), (false, true), "a_70 er for tung");
    assert!(chain.iter().all(|f| !(f.no_values && f.too_heavy)));
    match s.eval_input("h(x) = 1/0") {
        InputResult::Ok { object } => assert_eq!(flags(&object), (true, false)),
        other => panic!("{other:?}"),
    }
}

// CAS-definisjoner.

#[test]
fn a_cas_row_names_what_it_defines() {
    let mut s = Session::new();
    s.cas_eval(1, "p(x) := x^2", CasMode::Exact);
    s.cas_eval(2, "p(3) + 1", CasMode::Exact);
    s.cas_eval(3, "a := 4", CasMode::Exact);
    let rows = s.cas_rows();
    let defined: Vec<_> = rows.iter().map(|r| r.defines.as_deref()).collect();
    assert_eq!(defined, [Some("p"), None, Some("a")]);
}

// Statistikk.

#[test]
fn statistics_suggest_two_variables_for_two_columns_of_numbers() {
    let mut host = Host::new(None);
    host.session.sheet_paste("A1", "x\ty\tnavn\n1\t3\ta\n2\t5\tb").unwrap();
    let mut numeric = |range: &str| run(&mut host, "stats_columns", json!({ "range": range }));
    assert_eq!(numeric("A1:B3"), json!([0, 1]));
    assert_eq!(numeric("B1:C3"), json!([1]));
    assert_eq!(numeric("C1:C3"), json!([]));
}

// Flytting med piltaster.

#[test]
fn nudging_starts_from_where_the_point_is_now() {
    let mut host = Host::new(None);
    let a = input(&mut host, "A = (1, 1)");
    let step = json!({ "id": a, "delta": [0.1, 0.0, 0.0], "unitsPerPx": 0.01 });
    for _ in 0..3 {
        assert_eq!(run(&mut host, "nudge_point", step.clone()), json!(true));
    }
    assert_eq!(host.session.object(a).unwrap().text, "A = (1.3, 1)");
    run(&mut host, "set_surface", json!({ "surface": "space" }));
    let p = input(&mut host, "P = (0, 0, 1)");
    let up = json!({ "id": p, "delta": [0.0, 0.0, 0.5], "unitsPerPx": 0.01 });
    run(&mut host, "nudge_point", up.clone());
    run(&mut host, "nudge_point", up);
    assert_eq!(host.session.object(p).unwrap().text, "P = (0, 0, 2)");
}

// Eksamensfila.

#[cfg(unix)]
#[test]
fn an_exam_can_end_once_the_locked_exam_file_is_removed() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new();
    let file = dir.0.join("exam.json");
    fs::write(&file, "{ ikke json").unwrap();
    let writable = |on: bool| {
        let mode = if on { 0o755 } else { 0o555 };
        fs::set_permissions(&dir.0, fs::Permissions::from_mode(mode)).unwrap();
    };
    // I en skrivebeskyttet mappe lar fila seg ikke flytte.
    writable(false);
    let mut host = Host::with_exam(Some(dir.0.clone()), true);
    assert!(host.exam_active());
    let blocked = host.end_exam();
    writable(true);
    assert!(blocked.is_err(), "den uleselige fila skal ikke overskrives");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{ ikke json");
    fs::remove_file(&file).unwrap();
    host.end_exam().expect("når fila er ryddet bort, kan eksamen avsluttes");
    assert!(!host.exam_active());
    assert!(!Host::with_exam(Some(dir.0.clone()), true).exam_active());
}

#[test]
fn a_substitution_goes_where_it_keeps_the_definitions() {
    let mut host = Host::new(None);
    let ask = |host: &mut Host, row: usize, text: &str| {
        run(
            host,
            "cas_substitution",
            json!({ "row": row, "text": text, "variable": "x", "value": "3" }),
        )
    };
    let at = |row: usize, source: &str| json!({ "row": row, "source": source });
    assert_eq!(ask(&mut host, 1, "  x^2 "), at(1, "Substituer(x^2; x = 3)"));
    // Den tomme raden virker på svaret over; øverst er det ikke noe å sette inn i.
    assert_eq!(ask(&mut host, 3, ""), at(3, "Substituer($2; x = 3)"));
    assert_eq!(ask(&mut host, 1, " "), Value::Null);
    // En definisjon beholdes, og innsettingen skrives nederst.
    for (row, text) in [(1, "p := x^2"), (2, "x + 1")] {
        host.session.cas_eval(row, text, CasMode::Exact);
    }
    assert_eq!(ask(&mut host, 1, "p := x^2"), at(3, "Substituer($1; x = 3)"));
}

#[test]
fn the_snapshot_leaves_out_lists_the_caller_already_has() {
    let mut host = Host::new(None);
    input(&mut host, "a = 2");
    let first = run(&mut host, "ui_snapshot", json!({}));
    assert_eq!(first["objects"]["kind"], "all");
    assert_eq!(first["objects"]["items"], run(&mut host, "objects", json!({})));
    assert_eq!(first["document"], run(&mut host, "document_state", json!({})));
    assert_eq!(first["casRows"]["items"], run(&mut host, "cas_rows", json!({})));
    assert_eq!(first["tools"], run(&mut host, "customtool_list", json!({})));
    let stamps = |reply: &Value| {
        json!({ "objects": reply["objectsStamp"], "casRows": reply["casStamp"],
                "subtasks": reply["subtasksStamp"], "tools": reply["toolsStamp"] })
    };
    let known = stamps(&first);
    let again = run(&mut host, "ui_snapshot", json!({ "known": known }));
    let nothing = json!({ "kind": "changes", "changed": [], "removed": [], "order": null });
    assert_eq!(again["objects"], nothing);
    assert_eq!(again["casRows"], json!({ "kind": "changes", "len": 0, "changed": [] }));
    assert_eq!((&again["subtasks"], &again["tools"]), (&Value::Null, &Value::Null));
    assert_eq!(stamps(&again), known);
    // En CAS-rad som følger glideren, sendes igjen når svaret endrer seg.
    host.session.cas_eval(1, "a + 1", CasMode::Exact);
    let rows = run(&mut host, "ui_snapshot", json!({ "known": known }));
    assert_eq!(rows["casRows"]["changed"][0]["index"], 0);
    assert_eq!(rows["casRows"]["changed"][0]["row"]["output"]["text"], "3");
    assert_eq!(rows["tools"], Value::Null);
    let known = stamps(&rows);
    let a = run(&mut host, "objects", json!({}))[0]["id"].as_u64().unwrap();
    run(&mut host, "set_slider", json!({ "id": a, "value": 5.0, "gesture": 1 }));
    let moved = run(&mut host, "ui_snapshot", json!({ "known": known }));
    assert_eq!(moved["casRows"]["changed"][0]["row"]["output"]["text"], "6");
    assert_eq!(moved["objects"]["changed"][0]["id"], a);
    // Et merke motoren ikke ga sist (et svar som gikk tapt), gir hele listene.
    let stale = run(&mut host, "ui_snapshot", json!({ "known": known }));
    assert_eq!(
        (&stale["objects"]["kind"], &stale["casRows"]["kind"]),
        (&json!("all"), &json!("all"))
    );
    // Etter angre sendes hele listene, også med riktig merke.
    let known = stamps(&stale);
    run(&mut host, "undo", json!({}));
    let undone = run(&mut host, "ui_snapshot", json!({ "known": known }));
    assert_eq!(undone["objects"]["kind"], "all");
}
