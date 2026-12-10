//! Besvarelsen (B9 fase 3, `docs/besvarelse.md` K8–K10, P4, P5): svar per deloppgave, ●/○ per
//! rad, «mangler svar» på fanen og figuren per deloppgave, gjennom oppgavebytte, lagring, åpning,
//! sikkerhetskopi og angre.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use skolecas_api::rpc::call;
use skolecas_api::{AnswerView, CasMode, CasResult, CasRowDto, Host, Session, SurfaceKind};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("skolecas-answers-{}-{n}", std::process::id()));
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

/// Rad `text` sist på den valgte flaten.
fn put(s: &mut Session, text: &str) -> CasRowDto {
    let n = s.cas_rows().len() + 1;
    match s.cas_eval(n, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

fn view(host: &mut Host) -> AnswerView {
    // Kommandoen er dekket av kontrakttesten; her leses Rust-typen direkte.
    rpc(host, "answer_view", json!({}));
    host.session.answer_view()
}

fn letters(view: &AnswerView) -> Vec<Option<&str>> {
    view.sections.iter().map(|s| s.letter.as_deref()).collect()
}

fn answer<'a>(view: &'a AnswerView, letter: &str) -> &'a str {
    let section = view.sections.iter().find(|s| s.letter.as_deref() == Some(letter));
    section.and_then(|s| s.answer.as_deref()).expect(letter)
}

fn orphans(view: &AnswerView) -> Vec<(&str, &str)> {
    view.orphans.iter().map(|o| (o.letter.as_str(), o.text.as_str())).collect()
}

/// `missing` for hver oppgave i fanelisten.
fn missing(host: &mut Host) -> Vec<Vec<String>> {
    let list = rpc(host, "task_list", json!({}));
    list["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value(t["missing"].clone()).unwrap())
        .collect()
}

fn task_ids(host: &mut Host) -> Vec<Value> {
    let list = rpc(host, "task_list", json!({}));
    list["tasks"].as_array().unwrap().iter().map(|t| t["id"].clone()).collect()
}

/// Oppgave 1: `x + 1`, så a) og b) med en rad hver. Oppgave 2: bare `a)`.
fn two_tasks(host: &mut Host) {
    for text in ["x + 1", "a)", "2 + 3", "b)", "x^2 = 4"] {
        put(&mut host.session, text);
    }
    rpc(host, "answer_set", json!({ "letter": "a", "text": "Svaret er 5." }));
    rpc(host, "task_add", json!({}));
    put(&mut host.session, "a)");
}

fn assert_two_tasks(host: &mut Host) {
    assert_eq!(missing(host), [vec!["b".to_owned()], vec!["a".to_owned()]]);
    let ids = task_ids(host);
    rpc(host, "task_select", json!({ "id": ids[0] }));
    let v = view(host);
    assert_eq!(letters(&v), [None, Some("a"), Some("b")]);
    assert_eq!(answer(&v, "a"), "Svaret er 5.");
    assert_eq!(answer(&v, "b"), "");
    assert_eq!(v.missing, ["b"]);
    assert!(v.sections[0].answer.is_none(), "radene uten bokstav har ikke svarfelt");
}

#[test]
fn answers_follow_task_switches_saving_opening_and_the_backup() {
    let dir = TempDir::new();
    let data = dir.0.join("data");
    let mut host = Host::new(Some(data.clone()));
    two_tasks(&mut host);
    // Prikken stemmer også for den parkerte oppgaven.
    assert_two_tasks(&mut host);

    host.autosave().unwrap();
    let mut again = Host::new(Some(data));
    again.recover(true).unwrap();
    assert_two_tasks(&mut again);

    let path = dir.0.join("svar.skcas");
    host.save_to(path.clone()).unwrap();
    let saved = skolecas_doc::load(&path).unwrap();
    assert_eq!(saved.tasks[0].answers.get("a").map(String::as_str), Some("Svaret er 5."));
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert!(!other.dirty());
    assert_two_tasks(&mut other);
}

#[test]
fn writing_an_answer_makes_the_document_unsaved_and_clears_the_dot() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    put(&mut host.session, "a)");
    host.save_to(dir.0.join("a.skcas")).unwrap();
    assert!(!host.dirty());
    assert_eq!(missing(&mut host), [vec!["a".to_owned()]]);
    // Bare mellomrom er ikke et svar.
    rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "  \n" }));
    assert!(host.dirty());
    assert_eq!(missing(&mut host), [vec!["a".to_owned()]]);
    let list = rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "x = 2" }));
    assert_eq!(list["tasks"][0]["missing"], json!([]), "svaret gir den nye fanelisten");
    // Tom tekst fjerner svaret.
    rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "" }));
    assert!(view(&mut host).sections[0].answer.as_deref() == Some(""));
    assert_eq!(missing(&mut host), [vec!["a".to_owned()]]);
}

#[test]
fn bad_letters_and_long_answers_are_refused() {
    let mut host = Host::new(None);
    for letter in ["", "ab", "B", "æ", "1"] {
        let e = call(&mut host, "answer_set", json!({ "letter": letter, "text": "x" }));
        assert_eq!(e.expect_err(letter).code, "answer.badLetter", "{letter}");
    }
    let long = "x".repeat(skolecas_doc::MAX_ANSWER_CHARS + 1);
    let e = call(&mut host, "answer_set", json!({ "letter": "a", "text": long }));
    assert_eq!(e.expect_err("for langt").code, "answer.tooLong");
}

#[test]
fn a_task_with_only_an_answer_is_not_empty() {
    let mut host = Host::new(None);
    put(&mut host.session, "a)");
    rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "Ja." }));
    // Merket slettes; svaret står igjen uten deloppgave, og oppgaven er ikke tom.
    rpc(&mut host, "cas_delete", json!({ "row": 1 }));
    assert!(host.session.cas_rows().is_empty());
    let list = rpc(&mut host, "task_list", json!({}));
    assert_eq!(list["tasks"][0]["empty"], false);
    assert_eq!(orphans(&view(&mut host)), [("a", "Ja.")]);
    // Eleven sletter svaret selv; da er oppgaven tom.
    rpc(&mut host, "answer_set", json!({ "letter": "a", "text": "" }));
    assert_eq!(rpc(&mut host, "task_list", json!({}))["tasks"][0]["empty"], true);
}

#[test]
fn the_answer_follows_the_letter_when_the_marker_moves_is_renamed_or_deleted() {
    let mut host = Host::new(None);
    for text in ["a)", "1 + 1", "b)", "2 + 2"] {
        put(&mut host.session, text);
    }
    rpc(&mut host, "answer_set", json!({ "letter": "b", "text": "Fire." }));
    // Flyttes merket (en rad over slettes), står svaret fortsatt under b.
    rpc(&mut host, "cas_delete", json!({ "row": 2 }));
    assert_eq!(answer(&view(&mut host), "b"), "Fire.");
    // Nytt navn: b blir c. Svaret hører til b, så c mangler svar og b-svaret står uten merke.
    let row = host.session.cas_eval(2, "c)", CasMode::Exact);
    assert!(matches!(row, CasResult::Ok { .. }));
    let v = view(&mut host);
    assert_eq!(letters(&v), [Some("a"), Some("c")]);
    assert_eq!(answer(&v, "c"), "");
    assert_eq!(orphans(&v), [("b", "Fire.")]);
    // Angres navnet, er svaret tilbake under b.
    rpc(&mut host, "undo", json!({}));
    let v = view(&mut host);
    assert_eq!(answer(&v, "b"), "Fire.");
    assert!(v.orphans.is_empty());
    // Slettes merket, blir svaret stående til eleven sletter det.
    rpc(&mut host, "cas_delete", json!({ "row": 2 }));
    assert_eq!(orphans(&view(&mut host)), [("b", "Fire.")]);
}

#[test]
fn include_toggles_with_one_click_and_can_be_undone_and_saved() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    for text in ["a)", "1 + 1", "1/0"] {
        put(&mut host.session, text);
    }
    let included = |host: &mut Host| -> Vec<bool> {
        view(host).sections[0].rows.iter().map(|r| r.included).collect()
    };
    // Regelen: rader med feil er ute, resten inne. Merket er ikke en rad i besvarelsen.
    assert_eq!(included(&mut host), [true, false]);
    let click = |host: &mut Host, row: usize, input: &str, on: bool| {
        rpc(host, "cas_include", json!({ "row": row, "input": input, "included": on }));
    };
    click(&mut host, 2, "1 + 1", false);
    click(&mut host, 3, "1/0", true);
    assert_eq!(included(&mut host), [false, true]);
    rpc(&mut host, "undo", json!({}));
    assert_eq!(included(&mut host), [false, false]);
    rpc(&mut host, "redo", json!({}));
    assert_eq!(included(&mut host), [false, true]);
    // En gammel knapp (teksten står ikke lenger slik) endrer ingenting.
    click(&mut host, 2, "2 + 2", true);
    assert_eq!(included(&mut host), [false, true]);

    let path = dir.0.join("valg.skcas");
    host.save_to(path.clone()).unwrap();
    let mut other = Host::new(None);
    other.open(path.clone()).unwrap();
    assert_eq!(included(&mut other), [false, true]);
    // Tilbake til regelen: valget glemmes, så fila ikke har noe valg igjen.
    click(&mut other, 2, "1 + 1", true);
    click(&mut other, 3, "1/0", false);
    other.save_to(path.clone()).unwrap();
    let text = fs::read_to_string(&path).unwrap_or_default();
    let saved = skolecas_doc::load(&path).unwrap();
    let rows = &saved.tasks[0].plane.cas_rows;
    assert!(rows.iter().all(|r| r.included.is_none()), "{text}");
}

#[test]
fn a_choice_stays_when_the_row_is_rewritten() {
    let mut host = Host::new(None);
    put(&mut host.session, "1 + 1");
    rpc(&mut host, "cas_include", json!({ "row": 1, "input": "1 + 1", "included": false }));
    host.session.cas_eval(1, "2 + 2", CasMode::Exact);
    assert!(!view(&mut host).sections[0].rows[0].included);
}

#[test]
fn rows_in_3d_stand_under_the_same_letter_after_the_2d_rows() {
    let mut host = Host::new(None);
    for text in ["a)", "1 + 1"] {
        put(&mut host.session, text);
    }
    host.session.set_surface(SurfaceKind::Space);
    for text in ["a)", "2 + 2"] {
        put(&mut host.session, text);
    }
    let v = view(&mut host);
    assert_eq!(letters(&v), [Some("a")]);
    let surfaces: Vec<SurfaceKind> = v.sections[0].rows.iter().map(|r| r.surface).collect();
    assert_eq!(surfaces, [SurfaceKind::Plane, SurfaceKind::Space]);
}

/// Panelet står i 2D og sender ●/○ for en 3D-rad med `surface`; valget angres i 3D, ikke i 2D.
#[test]
fn include_on_a_3d_row_from_2d_is_undone_in_3d() {
    let mut host = Host::new(None);
    for text in ["a)", "1 + 1"] {
        put(&mut host.session, text);
    }
    host.session.set_surface(SurfaceKind::Space);
    put(&mut host.session, "a)");
    put(&mut host.session, "2 + 2");
    host.session.set_surface(SurfaceKind::Plane);
    let included = |host: &mut Host| -> Vec<bool> {
        view(host).sections[0].rows.iter().map(|r| r.included).collect()
    };
    assert_eq!(included(&mut host), [true, true]);
    let args = json!({ "row": 2, "input": "2 + 2", "included": false, "surface": "space" });
    rpc(&mut host, "cas_include", args);
    assert_eq!(included(&mut host), [true, false]);
    assert_eq!(host.session.selected_surface(), SurfaceKind::Plane, "2D er fortsatt valgt");
    rpc(&mut host, "undo", json!({ "surface": "space" }));
    assert_eq!(included(&mut host), [true, true]);
    rpc(&mut host, "redo", json!({ "surface": "space" }));
    assert_eq!(included(&mut host), [true, false]);
}

fn figure(host: &mut Host, letter: Option<&str>) -> Value {
    let args = json!({ "letter": letter, "widthPx": 300.0, "heightPx": 200.0 });
    rpc(host, "answer_figure", args)
}

fn inside(bounds: &Value, x: f64, y: f64) -> bool {
    let b = |k: &str| bounds[k].as_f64().unwrap();
    b("xmin") < x && x < b("xmax") && b("ymin") < y && y < b("ymax")
}

#[test]
fn the_figure_shows_the_rows_objects_and_what_they_build_on() {
    let mut host = Host::new(None);
    for text in ["a)", "A := (1, 2)", "b)", "B := A + (10, 0)", "c)", "2 + 3"] {
        put(&mut host.session, text);
    }
    let v = view(&mut host);
    let has: Vec<bool> = v.sections.iter().map(|s| s.figure).collect();
    assert_eq!(has, [true, true, false]);

    let a = figure(&mut host, Some("a"));
    assert!(a["svg"].as_str().is_some_and(|s| s.starts_with("<svg")), "{a}");
    assert!(inside(&a["bounds"], 1.0, 2.0) && !inside(&a["bounds"], 11.0, 2.0), "{a}");
    assert_eq!(a["adjusted"], false);
    // B bygger på A fra raden over, så begge er med i b-figuren.
    let b = figure(&mut host, Some("b"));
    assert!(inside(&b["bounds"], 1.0, 2.0) && inside(&b["bounds"], 11.0, 2.0), "{b}");
    // Sideforholdet følger bildet, så en enhet er like lang begge veier.
    let span = |b: &Value, lo: &str, hi: &str| b[hi].as_f64().unwrap() - b[lo].as_f64().unwrap();
    let ratio = span(&b["bounds"], "xmin", "xmax") / span(&b["bounds"], "ymin", "ymax");
    assert!((ratio - 1.5).abs() < 1e-9, "{ratio}");
    assert_eq!(figure(&mut host, Some("c"))["svg"], Value::Null);

    // En rad som er ute (○), er ikke med i figuren.
    rpc(&mut host, "cas_include", json!({ "row": 2, "input": "A := (1, 2)", "included": false }));
    assert!(!view(&mut host).sections[0].figure);
    assert_eq!(figure(&mut host, Some("a"))["svg"], Value::Null);
}

#[test]
fn an_adjusted_view_is_kept_per_letter_and_saved() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    for text in ["a)", "A := (1, 2)"] {
        put(&mut host.session, text);
    }
    let chosen = json!({ "xmin": -20.0, "xmax": 10.0, "ymin": -5.0, "ymax": 15.0 });
    rpc(&mut host, "answer_set_figure", json!({ "letter": "a", "bounds": chosen }));
    assert!(host.dirty());
    let a = figure(&mut host, Some("a"));
    assert_eq!(a["adjusted"], true);
    assert_eq!(a["bounds"]["xmin"], -20.0);
    assert_eq!(a["bounds"]["xmax"], 10.0);
    // Mens eleven justerer, går utsnittet i kallet foran det lagrede.
    let trying = json!({ "xmin": 0.0, "xmax": 3.0, "ymin": 0.0, "ymax": 2.0 });
    let args = json!({ "letter": "a", "bounds": trying, "widthPx": 300.0, "heightPx": 200.0 });
    assert_eq!(rpc(&mut host, "answer_figure", args)["bounds"]["xmax"], 3.0);
    // Et utsnitt uten areal nektes.
    let flat = json!({ "xmin": 1.0, "xmax": 1.0, "ymin": 0.0, "ymax": 2.0 });
    assert!(
        call(&mut host, "answer_set_figure", json!({ "letter": "a", "bounds": flat })).is_err()
    );

    let path = dir.0.join("utsnitt.skcas");
    host.save_to(path.clone()).unwrap();
    let mut other = Host::new(None);
    other.open(path).unwrap();
    assert_eq!(figure(&mut other, Some("a"))["bounds"]["xmin"], -20.0);
    // «Tilpass» viser det tilpassede uten å glemme det lagrede.
    let args = json!({ "letter": "a", "fitted": true, "widthPx": 300.0, "heightPx": 200.0 });
    let preview = rpc(&mut other, "answer_figure", args);
    assert!(inside(&preview["bounds"], 1.0, 2.0) && !inside(&preview["bounds"], -15.0, 2.0));
    assert_eq!(figure(&mut other, Some("a"))["bounds"]["xmin"], -20.0);
    // Tomt utsnitt gir det tilpassede tilbake.
    rpc(&mut other, "answer_set_figure", json!({ "letter": "a", "bounds": null }));
    let fitted = figure(&mut other, Some("a"));
    assert_eq!(fitted["adjusted"], false);
    assert!(inside(&fitted["bounds"], 1.0, 2.0) && !inside(&fitted["bounds"], -15.0, 2.0));
}

#[test]
fn answer_commands_are_refused_for_a_parked_task() {
    let mut host = Host::new(None);
    let first = task_ids(&mut host)[0].clone();
    rpc(&mut host, "task_add", json!({}));
    let e = call(&mut host, "answer_set", json!({ "letter": "a", "text": "x", "task": first }));
    assert_eq!(e.expect_err("parkert").code, "task.notActive");
}

// Rettingsrunde 1 etter Codex-review: ett funn, én test.

/// R4: et lagret utsnitt så stort at bredden blir uendelig, gir det tilpassede.
#[test]
fn r4_a_view_that_cannot_be_drawn_gives_the_fitted_one() {
    let mut host = Host::new(None);
    for text in ["a)", "A := (1, 2)"] {
        put(&mut host.session, text);
    }
    let huge = json!({ "xmin": -1e308, "xmax": 1e308, "ymin": -1.0, "ymax": 1.0 });
    rpc(&mut host, "answer_set_figure", json!({ "letter": "a", "bounds": huge }));
    let a = figure(&mut host, Some("a"));
    assert!(a["svg"].as_str().is_some(), "{a}");
    assert_eq!(a["adjusted"], false);
    assert!(inside(&a["bounds"], 1.0, 2.0), "{a}");
    // Også mens eleven justerer.
    let args = json!({ "letter": "a", "bounds": huge, "widthPx": 300.0, "heightPx": 200.0 });
    let trying = rpc(&mut host, "answer_figure", args);
    assert!(trying["svg"].as_str().is_some() && inside(&trying["bounds"], 1.0, 2.0), "{trying}");
}

/// R5: en ellipse og en halvsirkelbue står helt inne i den tilpassede figuren.
#[test]
fn r5_the_fitted_view_holds_the_whole_ellipse_and_arc() {
    let mut host = Host::new(None);
    for text in ["a)", "k := Ellipse((-19, 0), (19, 0), 20)"] {
        put(&mut host.session, text);
    }
    let a = figure(&mut host, Some("a"));
    assert!(inside(&a["bounds"], 19.5, 0.0) && inside(&a["bounds"], -19.5, 0.0), "{a}");
    // Endene og sentrum ligger på en linje; toppen av buen ligger 30 over.
    for text in ["b)", "M := (0, 0)", "P := (30, 0)", "Q := (-30, 0)", "Sirkelbue(M, P, Q)"] {
        put(&mut host.session, text);
    }
    let b = figure(&mut host, Some("b"));
    assert!(inside(&b["bounds"], 0.0, 29.5), "{b}");
}

/// R6: et listepunkt som ligger oppå et punkt fra en annen deloppgave, tegnes likevel.
#[test]
fn r6_a_list_point_on_a_point_from_another_subtask_is_drawn() {
    let mut host = Host::new(None);
    for text in ["a)", "A := (1, 2)", "b)", "L := {(1, 2), (5, 5)}"] {
        put(&mut host.session, text);
    }
    let svg = figure(&mut host, Some("b"))["svg"].as_str().unwrap().to_owned();
    assert_eq!(svg.matches("<circle").count(), 2, "{svg}");
}

/// R7: «Flytt til 3D» tar ●/○ med i samme angresteg.
#[test]
fn r7_move_to_3d_keeps_the_include_choice() {
    let dir = TempDir::new();
    let mut host = Host::new(None);
    let typed = put(&mut host.session, "(1, 2, 3)");
    assert!(typed.error.is_some(), "{typed:?}");
    // Raden har feil i 2D, så regelen holder den ute; eleven tar den med.
    rpc(&mut host, "cas_include", json!({ "row": 1, "input": "(1, 2, 3)", "included": true }));
    rpc(&mut host, "cas_move_to_space", json!({ "row": 1 }));
    let path = dir.0.join("flyttet.skcas");
    host.save_to(path.clone()).unwrap();
    let saved = skolecas_doc::load(&path).unwrap();
    assert_eq!(saved.tasks[0].space.cas_rows[0].included, Some(true));
    // Ett angresteg i 3D fjerner raden med valget.
    rpc(&mut host, "undo", json!({ "surface": "space" }));
    assert!(host.session.cas_rows_of(SurfaceKind::Space).is_empty());
}
