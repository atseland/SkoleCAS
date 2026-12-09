//! En CAS-rad som lager noe som kan tegnes (en funksjon av én variabel, et punkt, en kurve),
//! vises i grafikken med en gang den lagres.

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

/// Å1: alt som kan tegnes, vises ved Enter, hver rad som ett angresteg.
#[test]
fn everything_that_can_be_drawn_is_shown_at_once() {
    let mut s = Session::new();
    let drawn = ["A := (1, 2)", "Sirkel(A, 2)", "x^2 + y^2 = 4", "y = 2x + 1", "{(1, 1), (2, 2)}"];
    for (i, text) in drawn.iter().enumerate() {
        let row = eval(&mut s, i + 1, text);
        assert!(row.shown && row.error.is_none(), "{text}: {row:?}");
    }
    assert_eq!(names(&s).len(), drawn.len(), "{:?}", names(&s));
    for _ in drawn {
        assert!(s.undo());
    }
    assert!(names(&s).is_empty() && s.cas_rows().is_empty());
}

/// Å1: tall, tallister, likninger i x, løsninger og tekst blir ikke objekter, og CAS regner
/// fortsatt eksakt.
#[test]
fn numbers_solutions_and_text_are_not_drawn() {
    let mut s = Session::new();
    let rows = [
        ("k := 3", "k = 3"),
        ("{1, 2, 3}", "{1, 2, 3}"),
        ("x^2 = 4", "x^2 = 4"),
        ("Nullpunkt(x^2 - 1)", "x = -1 ∨ x = 1"),
        ("\"hei\"", "\"hei\""),
        ("sin(30)", "sin(30)"),
        ("Deriver(x^2)", "2*x"),
    ];
    for (i, (text, answer)) in rows.iter().enumerate() {
        let row = eval(&mut s, i + 1, text);
        assert!(!row.shown, "{text}: {row:?}");
        assert_eq!(row.output.map(|o| o.text).as_deref(), Some(*answer), "{text}");
    }
    assert!(names(&s).is_empty(), "{:?}", names(&s));
}

/// Å7: et objekt uten navn får navn når raden lagres.
#[test]
fn an_unnamed_point_gets_a_name() {
    let mut s = Session::new();
    assert!(eval(&mut s, 1, "(3, 4)").shown);
    assert_eq!(names(&s), ["A"]);
    // Navnet kan brukes i neste rad.
    assert!(eval(&mut s, 2, "Sirkel(A, 1)").shown);
}

#[test]
fn a_hidden_point_stays_hidden_when_edited() {
    let mut s = Session::new();
    eval(&mut s, 1, "A := (1, 2)");
    assert!(matches!(s.cas_show(1, false), CasResult::Ok { .. }));
    assert!(!eval(&mut s, 1, "A := (2, 2)").shown);
    assert!(names(&s).is_empty());
}
