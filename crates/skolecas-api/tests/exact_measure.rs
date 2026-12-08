//! Målinger på figurobjekter i CAS: eksakte når alt objektet bygger på er skrevet inn, ellers
//! numeriske. Begge får merket «Fra figuren».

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

fn mark(r: &CasRowDto) -> Option<String> {
    r.from_figure.as_ref().map(|m| m.message.clone())
}

fn make(s: &mut Session, text: &str) {
    match s.eval_input_with(text, Sliders::Create) {
        InputResult::Ok { .. } => {}
        other => panic!("{text}: {other:?}"),
    }
}

/// Glideren `t = 1` og trekanten `T` med hjørnene `A = (0, 0)`, `B = (4, 0)` og `C = (t, 3)`.
fn triangle() -> Session {
    let mut s = Session::new();
    for text in ["t = 1", "A = (0, 0)", "B = (4, 0)", "C = (t, 3)", "T = Mangekant(A, B, C)"] {
        make(&mut s, text);
    }
    s
}

fn id(s: &Session, name: &str) -> u64 {
    s.objects().into_iter().find(|o| o.name.as_deref() == Some(name)).expect(name).id
}

#[test]
fn distance_between_written_points_is_exact_and_marked() {
    let mut s = triangle();
    let r = eval(&mut s, 1, "Avstand(A, C)", CasMode::Exact);
    assert_eq!(answer(&r), "sqrt(10)");
    let mark = mark(&r).expect("merket");
    assert!(mark.starts_with("Fra figuren: "), "{mark}");
    assert!(mark.contains("t = 1"), "{mark}");
}

#[test]
fn area_of_a_written_polygon_is_exact() {
    let mut s = triangle();
    assert_eq!(answer(&eval(&mut s, 1, "Areal(T)", CasMode::Exact)), "6");
}

#[test]
fn perimeter_of_a_written_polygon_is_exact() {
    let mut s = triangle();
    let r = eval(&mut s, 1, "Omkrets(T)", CasMode::Exact);
    let text = answer(&r);
    assert!(text.contains("sqrt"), "eksakt uttrykk, ikke desimaltall: {text}");
    assert!(!text.contains('.'), "{text}");
}

#[test]
fn the_slider_is_the_unknown_when_solving_for_it() {
    let mut s = triangle();
    let sides = eval(&mut s, 1, "Løs(Avstand(A, C) + Avstand(B, C) + 4 = 12; t)", CasMode::Exact);
    assert_eq!(answer(&sides), "{t = 0, t = 4}");
    let perimeter = eval(&mut s, 2, "Løs(Omkrets(T) = 12; t)", CasMode::Exact);
    assert_eq!(answer(&perimeter), "{t = 0, t = 4}");
}

#[test]
fn the_exact_measure_follows_the_slider() {
    let mut s = triangle();
    eval(&mut s, 1, "Avstand(A, C)", CasMode::Exact);
    assert!(s.set_slider(id(&s, "t"), 2.0, None));
    let moved = &s.cas_rows()[0];
    assert_eq!(answer(moved), "sqrt(13)");
    assert!(mark(moved).is_some_and(|m| m.contains("t = 2")), "{:?}", mark(moved));
}

#[test]
fn points_with_decimal_coordinates_are_measured_with_decimals() {
    let mut s = Session::new();
    make(&mut s, "P = (1.25, 0)");
    make(&mut s, "Q = (0, 2.5)");
    let r = eval(&mut s, 1, "Avstand(P, Q)", CasMode::Exact);
    assert_eq!(answer(&r), "2.795084972");
    assert_eq!(mark(&r).as_deref(), Some("Fra figuren: P, Q"));
}

#[test]
fn points_found_by_construction_are_still_measured_numerically() {
    let mut s = triangle();
    make(&mut s, "M = Midtpunkt(A, C)");
    let r = eval(&mut s, 1, "Avstand(A, M)", CasMode::Exact);
    assert_eq!(answer(&r), "1.58113883");
    assert!(mark(&r).is_some());
}

#[test]
fn the_unknown_of_a_solve_row_is_not_in_the_mark() {
    let mut s = Session::new();
    make(&mut s, "t = 1");
    let solved = eval(&mut s, 1, "t^2 = 4", CasMode::Solve);
    assert_eq!(answer(&solved), "{t = -2, t = 2}");
    assert_eq!(mark(&solved), None);
}
