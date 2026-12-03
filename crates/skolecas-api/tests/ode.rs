//! Differensiallikninger, matriser i algebrafeltet og vekstformler, gjennom [`Session`].

use skolecas_api::{CasMode, CasResult, Engines, InputResult, ObjectDto, ObjectKind, Session};

fn session() -> Session {
    Session::with_engines(Engines::symbolic())
}

#[track_caller]
fn input(s: &mut Session, text: &str) -> ObjectDto {
    match s.eval_input(text) {
        InputResult::Ok { object } => {
            assert!(object.error.is_none(), "{text}: {:?}", object.error);
            *object
        }
        other => panic!("{text}: {other:?}"),
    }
}

fn object(s: &Session, name: &str) -> ObjectDto {
    s.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).expect(name)
}

fn exact(o: &ObjectDto) -> String {
    o.exact_value.as_ref().map_or_else(String::new, |v| v.text.clone())
}

fn decimal(o: &ObjectDto) -> String {
    o.decimal_value.as_ref().map_or_else(String::new, |v| v.text.clone())
}

#[track_caller]
fn cas(s: &mut Session, row: usize, text: &str) -> String {
    match s.cas_eval(row, text, CasMode::Exact) {
        CasResult::Ok { row } => {
            assert!(row.error.is_none(), "{text}: {:?}", row.error);
            row.output.map_or_else(String::new, |o| o.text)
        }
        other => panic!("{text}: {other:?}"),
    }
}

/// Lagre, last inn i en ny økt og sammenlign objektene.
fn reloaded(s: &Session) -> Session {
    let document = s.to_document().expect("lagres");
    let mut loaded = session();
    loaded.load_document(&document).expect("lastes");
    let shown = |s: &Session| -> Vec<(Option<String>, ObjectKind, String, String)> {
        s.objects().iter().map(|o| (o.name.clone(), o.kind, o.text.clone(), exact(o))).collect()
    };
    assert_eq!(shown(&loaded), shown(s));
    loaded
}

#[test]
fn a_solution_with_initial_values_is_a_graph_that_follows_sliders() {
    let mut s = session();
    let f = input(&mut s, "LøsODE(y' = k y, y(0) = 3)");
    assert_eq!(f.kind, ObjectKind::Function);
    assert_eq!(exact(&f), "3*e^x");
    let k = object(&s, "k");
    assert!(s.set_slider(k.id, 2.0, None));
    assert_eq!(exact(&object(&s, "f")), "3*e^(2*x)");
    input(&mut s, "A = (1, f(1))");
    assert!(decimal(&object(&s, "A")).starts_with("(1, 22.1"), "{}", decimal(&object(&s, "A")));
    input(&mut s, "g(x) = LøsODE(y'' + y = 0, y(0) = 0, y'(0) = 1)");
    assert_eq!(exact(&object(&s, "g")), "sin(x)");
    let general = input(&mut s, "LøsODE(y' = y^2)");
    assert_eq!(general.kind, ObjectKind::List);
    assert_eq!(exact(&general), "{y = -1/(C_1 + x), y = 0}");
    input(&mut s, "h(t) = LøsODE(dN/dt = 0.5 N, N(0) = 4)");
    assert_eq!(exact(&object(&s, "h")), "4*e^(t/2)");
    reloaded(&s);
}

#[test]
fn cas_rows_solve_differential_equations() {
    let mut s = session();
    assert_eq!(cas(&mut s, 1, "LøsODE(y' = 2y, y(0) = 3)"), "y = 3*e^(2*x)");
    assert_eq!(cas(&mut s, 2, "r := 1/5"), "r = 1/5");
    assert_eq!(
        cas(&mut s, 3, "SolveODE(y' = r y (1 - y/100), y(0) = 10)"),
        "y = 100/(9*e^(-x/5) + 1)"
    );
    assert_eq!(cas(&mut s, 4, "LøsODE(dy/dx = x/y, y(0) = 2)"), "y = sqrt(x^2 + 4)");
    reloaded(&s);
}

#[test]
fn matrices_are_objects() {
    let mut s = session();
    let a = input(&mut s, "A = [[1, 2], [3, 4]]");
    assert_eq!(a.kind, ObjectKind::Matrix);
    assert!(a.latex.contains("bmatrix"), "{}", a.latex);
    assert_eq!(decimal(&input(&mut s, "d = Determinant(A)")), "-2");
    let inverse = input(&mut s, "B = A^(-1)");
    assert_eq!(inverse.kind, ObjectKind::Matrix);
    assert_eq!(decimal(&inverse), "[[-2, 1], [1.5, -0.5]]");
    assert!(inverse.exact_value.as_ref().is_some_and(|v| v.latex.contains("bmatrix")));
    assert_eq!(decimal(&input(&mut s, "C = A*B")), "[[1, 0], [0, 1]]");
    // En kommando med matrisesvar uten navngitt matrise har også desimaltall.
    assert_eq!(decimal(&input(&mut s, "Invers([[1, 2], [3, 4]])")), "[[-2, 1], [1.5, -0.5]]");
    input(&mut s, "M = [[t, 0], [0, 2]]");
    assert_eq!(decimal(&input(&mut s, "e1 = Determinant(M)")), "2");
    let t = object(&s, "t");
    assert!(s.set_slider(t.id, 3.0, None));
    assert_eq!(decimal(&object(&s, "e1")), "6");
    assert_eq!(cas(&mut s, 1, "Determinant(A)"), "-2");
    assert_eq!(cas(&mut s, 2, "A^2"), "[[7, 10], [15, 22]]");
    for bad in ["A + 1", "f(x) = x*A", "Invers([[1, 2], [2, 4]])"] {
        assert!(matches!(s.eval_input(bad), InputResult::Error { .. }), "{bad}");
    }
    let said = s.a11y_describe(&[object(&s, "A").id], "nb");
    assert!(said[0].starts_with("Matrisen A: matrise med 2 rader"), "{said:?}");
    reloaded(&s);
}

#[test]
fn numbered_names_before_a_bracket_are_products() {
    let mut s = session();
    let k = input(&mut s, "K = K0 (1 + r/100)^n");
    assert_eq!(k.text, "K = K0*(1 + r/100)^n");
    assert_eq!(object(&s, "K0").kind, ObjectKind::Number);
    // En definert funksjon med tall i navnet kalles fortsatt.
    input(&mut s, "f1(x) = x^2");
    assert_eq!(decimal(&input(&mut s, "b = f1(3)")), "9");
    reloaded(&s);
}

#[test]
fn degree_signs_follow_through_defined_functions() {
    let mut s = session();
    let mut settings = serde_json::to_value(s.settings()).unwrap();
    settings["angleUnit"] = "degrees".into();
    s.set_settings(serde_json::from_value(settings).unwrap());
    input(&mut s, "f(x) = sin(x) - 0.5");
    assert_eq!(exact(&input(&mut s, "Løs(f(x) = 0, x, 0, 360)")), "x = 30° ∨ x = 150°");
    assert_eq!(cas(&mut s, 1, "Løs(f(x) = 0, x, 0, 360)"), "x = 30° ∨ x = 150°");
    assert_eq!(cas(&mut s, 2, "g(x) := 2cos(x) - 1"), "g(x) = 2*cos(x) - 1");
    assert_eq!(cas(&mut s, 3, "Løs(g(x) = 0, x, 0, 360)"), "x = 60° ∨ x = 300°");
    assert_eq!(cas(&mut s, 4, "h(x) := x - 30"), "h(x) = x - 30");
    assert_eq!(cas(&mut s, 5, "Løs(h(x) = 0, x)"), "{x = 30}");
}
