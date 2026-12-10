//! Om en CAS-rad `navn = høyreside` er en definisjon eller en likning: reglene, valget som
//! lagres, og filer uten valget.

use skolecas_api::{CasMode, CasReading, CasResult, CasRowDto, Session};
use skolecas_doc::{Interpretation, from_bytes, to_bytes};

fn put(s: &mut Session, row: usize, text: &str) -> CasRowDto {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{text}: {error:?}"),
    }
}

fn reading(row: &CasRowDto) -> Option<CasReading> {
    row.interpretation.as_ref().map(|i| i.reading)
}

fn text(row: &CasRowDto) -> &str {
    &row.output.as_ref().expect("svar").text
}

/// Raden `text` etter radene i `before`.
fn after(before: &[&str], text: &str) -> CasRowDto {
    let mut s = Session::new();
    for (i, line) in before.iter().enumerate() {
        put(&mut s, i + 1, line);
    }
    put(&mut s, before.len() + 1, text)
}

#[test]
fn a_new_name_with_a_scalar_value_asks_and_is_drawn_as_a_definition_meanwhile() {
    // Q11 + Q12 (brukerens valg 2026-12-09): `a = 5` med nytt a spør, og regnes som definisjon til
    // eleven har valgt (orkestratorens valg), så radene under ser a.
    for typed in ["a = 3", "k = 2a", "b = sqrt(4)", "c = 1/3 + pi"] {
        let row = after(&[], typed);
        assert_eq!(reading(&row), Some(CasReading::Ask), "{typed}");
        assert!(row.defines.is_some(), "{typed} regnes som definisjon mens raden spør");
    }
    let mut s = Session::new();
    put(&mut s, 1, "a = 5");
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Ask));
    assert_eq!(text(&put(&mut s, 2, "a + 1")), "6");
}

#[test]
fn a_function_form_or_a_non_scalar_value_is_a_definition_without_asking() {
    for typed in ["f(x) = 2x + 1", "A = (1, 2)", "L = {1, 2, 3}", "t = \"hei\""] {
        let row = after(&[], typed);
        assert_eq!(reading(&row), Some(CasReading::Definition), "{typed}");
        assert!(row.defines.is_some(), "{typed} definerer");
    }
}

#[test]
fn a_saved_choice_wins_over_the_question_for_a_new_name() {
    let mut s = Session::new();
    put(&mut s, 1, "a = 5");
    s.cas_interpret(1, Some(Interpretation::Equation));
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Equation));
    assert!(s.cas_rows()[0].defines.is_none());
    s.cas_interpret(1, Some(Interpretation::Definition));
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Definition));
    let document = s.to_document().unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&document).unwrap();
    assert_eq!(reading(&loaded.cas_rows()[0]), Some(CasReading::Definition));
    // En fil lagret før Q11 (`a = 5` uten lagret valg) åpnes med samme verdier, og spør nå.
    let mut old = document;
    old.tasks[0].plane.cas_rows[0].interpretation = None;
    let mut plain = Session::new();
    plain.load_document(&old).unwrap();
    assert_eq!(reading(&plain.cas_rows()[0]), Some(CasReading::Ask));
    assert_eq!(plain.cas_rows()[0].defines.as_deref(), Some("a"));
}

#[test]
fn an_unknown_like_x_still_falls_back_to_an_equation() {
    let row = after(&[], "x = 5");
    assert_eq!(reading(&row), Some(CasReading::Ask));
    assert!(row.defines.is_none());
}

#[test]
fn a_definition_is_used_by_later_rows() {
    let mut s = Session::new();
    put(&mut s, 1, "a = 3");
    assert_eq!(text(&put(&mut s, 2, "a + 1")), "4");
}

#[test]
fn a_left_side_that_is_no_name_or_a_right_side_with_the_name_is_an_equation() {
    for typed in ["2x + 1 = 7", "x = 2x - 3", "a = a + 1"] {
        let row = after(&[], typed);
        assert!(row.defines.is_none(), "{typed}");
        assert_ne!(reading(&row), Some(CasReading::Definition), "{typed}");
    }
    assert_eq!(reading(&after(&[], "2x + 1 = 7")), None, "ingen valg uten navn");
    assert_eq!(reading(&after(&[], "x = 2x - 3")), None, "sirkulær definisjon kan ikke velges");
}

#[test]
fn the_app_asks_for_x_y_z_and_for_names_defined_only_below() {
    for typed in ["x = 3", "y = 2x + 1"] {
        assert_eq!(reading(&after(&[], typed)), Some(CasReading::Ask), "{typed}");
    }
    // z er en koordinat i rommet: i 2D er `z = 1` et romuttrykk, ikke et valg (to flater).
    let row = after(&[], "z = 1");
    assert_eq!(reading(&row), None);
    assert_eq!(row.error.as_ref().map(|e| e.code.as_str()), Some("plane.spaceValue"));
    // Q10 + Q13 (2026-12-09): et navn definert ovenfor gir ikke noe valg, og raden er nektet.
    for above in ["a = 3", "a := 3"] {
        let row = after(&[above], "a = 5");
        assert_eq!(reading(&row), None, "{above}");
        assert_eq!(row.defined_in, Some(1), "{above}");
        assert_eq!(row.error.as_ref().map(|e| e.code.as_str()), Some("cas.nameTaken"));
    }
    // Et navn som bare er definert lenger ned, spør som før.
    let mut s = Session::new();
    put(&mut s, 1, "x = 5");
    put(&mut s, 2, "x := 3");
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Ask));
}

#[test]
fn a_second_definition_of_a_name_is_an_error_naming_the_first_row() {
    for (above, typed) in [("a := 3", "a := 5"), ("f(x) = x", "f(x) := 2"), ("a = 3", "a := 5")] {
        let mut s = Session::new();
        put(&mut s, 1, above);
        let CasResult::Ok { row } = s.cas_eval(2, typed, CasMode::Exact) else {
            panic!("{above} / {typed}: raden skal finnes med feil")
        };
        let code = row.error.as_ref().map(|e| e.code.as_str());
        assert_eq!(code, Some("cas.alreadyDefined"), "{above} / {typed}");
        assert_eq!(row.defined_in, Some(1), "{above} / {typed}");
    }
}

#[test]
fn walrus_always_defines_and_never_asks() {
    let row = after(&[], "a := 5");
    assert!(row.interpretation.is_none());
    assert_eq!(row.defines.as_deref(), Some("a"));
    assert!(after(&[], "x := 3").interpretation.is_none());
}

#[test]
fn the_choice_decides_and_is_a_single_undo_step() {
    let mut s = Session::new();
    put(&mut s, 1, "x = 3");
    put(&mut s, 2, "x + 1");
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Ask));
    let CasResult::Ok { row } = s.cas_interpret(1, Some(Interpretation::Definition)) else {
        panic!("valget feilet")
    };
    assert_eq!(reading(&row), Some(CasReading::Definition));
    assert_eq!(row.defines.as_deref(), Some("x"));
    assert_eq!(row.input, "x = 3", "inntastingen er uendret");
    assert_eq!(text(&s.cas_rows()[1]), "4");
    s.cas_interpret(1, Some(Interpretation::Equation));
    // `x + 1` er nå en funksjon som grafikken viser som «f», og raden sier det.
    assert_eq!(text(&s.cas_rows()[1]), "f(x) = x + 1");
    assert!(s.undo());
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Definition));
    assert_eq!(text(&s.cas_rows()[1]), "4");
    s.cas_interpret(1, None);
    assert_eq!(reading(&s.cas_rows()[0]), Some(CasReading::Ask));
}

#[test]
fn choosing_definition_above_a_later_definition_gives_the_later_one_the_error() {
    let mut s = Session::new();
    put(&mut s, 1, "a = 5");
    put(&mut s, 2, "a := 3");
    s.cas_interpret(1, Some(Interpretation::Definition));
    let rows = s.cas_rows();
    assert_eq!(rows[0].defines.as_deref(), Some("a"));
    assert_eq!(rows[1].error.as_ref().map(|e| e.code.as_str()), Some("cas.alreadyDefined"));
    assert_eq!(rows[1].defined_in, Some(1));
}

#[test]
fn a_decided_row_can_be_switched_to_an_equation() {
    let mut s = Session::new();
    put(&mut s, 1, "a = 3");
    s.cas_interpret(1, Some(Interpretation::Equation));
    let rows = s.cas_rows();
    assert_eq!(reading(&rows[0]), Some(CasReading::Equation));
    assert!(rows[0].defines.is_none());
}

#[test]
fn editing_the_text_drops_the_choice() {
    let mut s = Session::new();
    put(&mut s, 1, "x = 3");
    s.cas_interpret(1, Some(Interpretation::Definition));
    assert_eq!(reading(&put(&mut s, 1, "x = 3")), Some(CasReading::Definition));
    assert_eq!(reading(&put(&mut s, 1, "x = 4")), Some(CasReading::Ask));
}

#[test]
fn the_choice_is_saved_and_a_file_without_it_opens_as_before() {
    let mut s = Session::new();
    put(&mut s, 1, "x = 3");
    s.cas_interpret(1, Some(Interpretation::Definition));
    let document = s.to_document().unwrap();
    assert_eq!(
        document.tasks[0].plane.cas_rows[0].interpretation,
        Some(Interpretation::Definition)
    );
    let reopened = from_bytes(&to_bytes(&document).unwrap()).unwrap();
    let mut loaded = Session::new();
    loaded.load_document(&reopened).unwrap();
    assert_eq!(reading(&loaded.cas_rows()[0]), Some(CasReading::Definition));
    assert_eq!(text(&put(&mut loaded, 2, "x + 1")), "4");

    let mut old = document;
    old.tasks[0].plane.cas_rows[0].interpretation = None;
    let mut plain = Session::new();
    plain.load_document(&old).unwrap();
    assert_eq!(reading(&plain.cas_rows()[0]), Some(CasReading::Ask), "reglene gjelder igjen");
}
