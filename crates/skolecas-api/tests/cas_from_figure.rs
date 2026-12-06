//! CAS-rader som bruker navn fra figuren, sier det under svaret.

use skolecas_api::{CasMode, CasResult, CasRowDto, InputResult, Session};
use skolecas_geo::Sliders;

fn row(result: CasResult) -> CasRowDto {
    match result {
        CasResult::Ok { row } => *row,
        CasResult::Error { error, .. } => panic!("{error:?}"),
    }
}

fn eval(s: &mut Session, line: usize, text: &str, mode: CasMode) -> CasRowDto {
    row(s.cas_eval(line, text, mode))
}

fn answer(r: &CasRowDto) -> String {
    r.output.as_ref().map(|o| o.text.clone()).unwrap_or_else(|| panic!("{:?}", r.error))
}

/// Merket slik det står under svaret.
fn mark(r: &CasRowDto) -> Option<String> {
    r.from_figure.as_ref().map(|m| m.message.clone())
}

fn make(s: &mut Session, text: &str) {
    match s.eval_input_with(text, Sliders::Create) {
        InputResult::Ok { .. } => {}
        other => panic!("{text}: {other:?}"),
    }
}

fn named(s: &Session, name: &str) -> skolecas_api::ObjectDto {
    s.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).expect(name)
}

#[test]
fn a_row_written_first_is_marked_once_the_figure_defines_its_names() {
    let mut s = Session::new();
    let expanded = eval(&mut s, 1, "(a+b)^2", CasMode::Expand);
    assert_eq!(answer(&expanded), "a^2 + 2*a*b + b^2");
    assert_eq!(mark(&expanded), None);
    // Uten valget lages ingen glidere, og raden endres ikke.
    assert!(matches!(s.eval_input("f(x) = a x^2 + b"), InputResult::Error { .. }));
    assert_eq!(answer(&s.cas_rows()[0]), "a^2 + 2*a*b + b^2");
    // Med gliderne henter raden verdiene derfra, og sier det.
    make(&mut s, "f(x) = a x^2 + b");
    let after = &s.cas_rows()[0];
    assert_eq!(answer(after), "4");
    assert_eq!(mark(after).as_deref(), Some("Fra figuren: a = 1, b = 1"));
}

#[test]
fn the_mark_follows_the_slider() {
    let mut s = Session::new();
    make(&mut s, "a = 1");
    let first = eval(&mut s, 1, "a + 1", CasMode::Exact);
    assert_eq!(
        (answer(&first).as_str(), mark(&first).as_deref()),
        ("2", Some("Fra figuren: a = 1"))
    );
    let a = named(&s, "a").id;
    assert!(s.set_slider(a, 3.0, None));
    let moved = &s.cas_rows()[0];
    assert_eq!((answer(moved).as_str(), mark(moved).as_deref()), ("4", Some("Fra figuren: a = 3")));
}

#[test]
fn solve_gets_both_the_note_and_the_mark() {
    let mut s = Session::new();
    make(&mut s, "f(x) = a x^2 + b");
    let solved = eval(&mut s, 1, "a x^2 + b = 0", CasMode::Solve);
    assert_eq!(answer(&solved), "{}");
    assert!(solved.note.is_some(), "tom løsningsmengde forklares");
    assert_eq!(mark(&solved).as_deref(), Some("Fra figuren: a = 1, b = 1"));
}

#[test]
fn references_inherit_the_mark_and_local_names_carry_it() {
    let mut s = Session::new();
    make(&mut s, "a = 2");
    let first = eval(&mut s, 1, "a + 1", CasMode::Exact);
    let second = eval(&mut s, 2, "$1 * 10", CasMode::Exact);
    assert_eq!(answer(&second), "30");
    assert_eq!(mark(&first), mark(&second));
    // En lokal definisjon bygget på figuren bærer merket videre.
    let local = eval(&mut s, 3, "k := a + 1", CasMode::Exact);
    assert_eq!(mark(&local).as_deref(), Some("Fra figuren: a = 2"));
    let used = eval(&mut s, 4, "k^2", CasMode::Exact);
    assert_eq!(answer(&used), "9");
    assert_eq!(mark(&used).as_deref(), Some("Fra figuren: a = 2"));
    // `#n` kopierer teksten og følger ikke med, så den nye raden har ingenting fra figuren.
    let copied = eval(&mut s, 5, "#2 + 1", CasMode::Exact);
    assert_eq!(answer(&copied), "31");
    assert_eq!(mark(&copied), None);
}

#[test]
fn local_definitions_and_rows_without_names_have_no_mark() {
    let mut s = Session::new();
    make(&mut s, "a = 2");
    let local = eval(&mut s, 1, "b := 3", CasMode::Exact);
    assert_eq!(mark(&local), None);
    let uses_local = eval(&mut s, 2, "b + 1", CasMode::Exact);
    assert_eq!((answer(&uses_local).as_str(), mark(&uses_local)), ("4", None));
    assert_eq!(mark(&eval(&mut s, 3, "1 + 1", CasMode::Exact)), None);
    // Et lokalt navn skygger for figuren.
    let shadowed = eval(&mut s, 4, "a := 7", CasMode::Exact);
    assert_eq!(mark(&shadowed), None);
    assert_eq!(mark(&eval(&mut s, 5, "a + 1", CasMode::Exact)), None);
}

#[test]
fn functions_show_their_definition_and_other_objects_their_name() {
    let mut s = Session::new();
    make(&mut s, "f(x) = x^2");
    make(&mut s, "A = (1, 2)");
    let function = eval(&mut s, 1, "f(3)", CasMode::Exact);
    assert_eq!(mark(&function).as_deref(), Some("Fra figuren: f(x) = x^2"));
    let point = eval(&mut s, 2, "x(A) + 1", CasMode::Exact);
    assert_eq!(answer(&point), "2");
    assert_eq!(mark(&point).as_deref(), Some("Fra figuren: A"));
}

#[test]
fn objects_a_row_has_shown_itself_are_not_figure_names() {
    let mut s = Session::new();
    eval(&mut s, 1, "x^2", CasMode::Keep);
    assert!(matches!(s.cas_show(1, true), CasResult::Ok { .. }));
    let name = s.objects()[0].name.clone().unwrap();
    let uses = eval(&mut s, 2, &format!("{name}(3)"), CasMode::Exact);
    assert_eq!(answer(&uses), "9");
    assert_eq!(mark(&uses), None);
}

#[test]
fn the_markdown_export_carries_the_mark() {
    let mut s = Session::new();
    make(&mut s, "a = 2");
    eval(&mut s, 1, "a + 1", CasMode::Exact);
    eval(&mut s, 2, "5 + 1", CasMode::Exact);
    let text = s.export_markdown().unwrap();
    assert!(text.contains("| 3<br>Fra figuren: a = 2 |"), "{text}");
    assert!(text.contains("| 6 |"), "{text}");
}
