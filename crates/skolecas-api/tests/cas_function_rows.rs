//! En CAS-rad som definerer en funksjon av én variabel, vises i grafikken med en gang den lagres.

use skolecas_api::{CasMode, CasResult, Session};

fn eval(s: &mut Session, row: usize, text: &str) -> skolecas_api::CasRowDto {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        other => panic!("{other:?}"),
    }
}

fn names(s: &Session) -> Vec<String> {
    s.construction().objects().map(|o| o.name.clone()).collect()
}

#[test]
fn a_function_is_shown_at_once() {
    let mut s = Session::new();
    let row = eval(&mut s, 1, "f(x) := x^2 - 3x");
    assert!(row.shown, "{row:?}");
    assert_eq!(names(&s), ["f"]);
}

#[test]
fn saving_the_row_and_showing_it_is_one_undo_step() {
    let mut s = Session::new();
    eval(&mut s, 1, "f(x) := x^2");
    assert!(s.undo());
    assert!(names(&s).is_empty());
    assert!(s.cas_rows().is_empty());
    assert!(s.redo());
    assert_eq!(names(&s), ["f"]);
    assert!(s.cas_rows()[0].shown);
}

#[test]
fn hiding_is_remembered_when_the_row_is_edited() {
    let mut s = Session::new();
    eval(&mut s, 1, "f(x) := x^2");
    let row = match s.cas_show(1, false) {
        CasResult::Ok { row } => *row,
        other => panic!("{other:?}"),
    };
    assert!(!row.shown);
    let row = eval(&mut s, 1, "f(x) := x^3");
    assert!(!row.shown, "{row:?}");
    assert!(names(&s).is_empty());
}

#[test]
fn a_row_that_becomes_a_function_is_shown() {
    let mut s = Session::new();
    assert!(!eval(&mut s, 1, "3 + 4").shown);
    assert!(eval(&mut s, 1, "f(x) := x + 1").shown);
}

#[test]
fn a_function_needing_new_sliders_stays_unshown() {
    let mut s = Session::new();
    let row = eval(&mut s, 1, "f(x) := a x + 1");
    assert!(!row.shown && row.error.is_none(), "{row:?}");
    assert!(names(&s).is_empty(), "{:?}", names(&s));
    // Eleven kan fortsatt bruke øyet; det lager glidere.
    assert!(matches!(
        s.cas_show_with(1, true, skolecas_geo::Sliders::Create),
        CasResult::Ok { .. }
    ));
}

#[test]
fn other_rows_are_not_shown() {
    let mut s = Session::new();
    assert!(!eval(&mut s, 1, "a := 3").shown);
    assert!(!eval(&mut s, 2, "g(x, y) := x + y").shown);
    assert!(names(&s).is_empty());
}
