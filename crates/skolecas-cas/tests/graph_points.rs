//! `graph_points`: nullpunkter og topp- og bunnpunkter som tall, til grafen og skjermleseren.

use skolecas_cas::{Wanted, graph_points, graph_points_in};
use skolecas_expr::parse;

fn roots(text: &str, range: Option<(f64, f64)>) -> skolecas_cas::GraphPoints {
    graph_points(Wanted::Roots, &parse(text).unwrap(), "x", range)
}

fn xs(found: &skolecas_cas::GraphPoints) -> Vec<f64> {
    found.points.iter().map(|p| p.x).collect()
}

#[track_caller]
fn close(found: &[f64], expected: &[f64]) {
    assert_eq!(found.len(), expected.len(), "{found:?} != {expected:?}");
    for (a, b) in found.iter().zip(expected) {
        assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{found:?} != {expected:?}");
    }
}

#[test]
fn polynomials_and_exponentials_are_exact_and_complete() {
    let p = roots("x^3 - 4x", None);
    close(&xs(&p), &[-2.0, 0.0, 2.0]);
    assert!(!p.approximate && p.complete && p.searched.is_none());
    let e = roots("e^x - 100", None);
    close(&xs(&e), &[100f64.ln()]);
    assert!(!e.approximate && e.complete);
    close(&xs(&roots("ln(x) - 5", None)), &[5f64.exp()]);
}

#[test]
fn extrema_come_with_their_kind_and_value() {
    let f = parse("x^3 - 3x").unwrap();
    let found = graph_points(Wanted::Extrema, &f, "x", None);
    assert_eq!(found.points.len(), 2);
    let (min, max) = (found.points[1], found.points[0]);
    assert!(max.kind != min.kind);
    assert!((max.x + 1.0).abs() < 1e-9 && (max.y - 2.0).abs() < 1e-9);
    assert!((min.x - 1.0).abs() < 1e-9 && (min.y + 2.0).abs() < 1e-9);
    assert!(found.complete);
}

fn roots_in(text: &str, view: (f64, f64)) -> skolecas_cas::GraphPoints {
    graph_points_in(Wanted::Roots, &parse(text).unwrap(), "x", view)
}

#[test]
fn a_periodic_function_has_no_answer_without_a_view_and_says_so() {
    let found = roots("sin(x)", None);
    assert!(found.points.is_empty() && found.needs_view && found.searched.is_none());
}

#[test]
fn a_periodic_function_is_searched_in_the_view_and_says_so() {
    let found = roots_in("sin(x)", (-10.0, 10.0));
    assert_eq!(found.searched, Some((-10.0, 10.0)));
    assert!(found.approximate);
    // -3π, -2π, -π, 0, π, 2π, 3π.
    assert_eq!(found.points.len(), 7);
    let other = roots_in("sin(x)", (100.0, 110.0));
    assert!(other.points.iter().all(|p| p.x > 100.0 && p.x < 110.0));
    assert_eq!(other.points.len(), 4);
}

#[test]
fn a_half_open_domain_is_searched_from_its_end_to_the_edge_of_the_view() {
    let f = parse("f(x) := sin(x), x >= 0").unwrap();
    let found = graph_points_in(Wanted::Roots, &f, "x", (-10.0, 7.0));
    assert_eq!(found.searched, Some((0.0, 7.0)));
    assert!(found.points.iter().all(|p| p.x >= 0.0 && p.x <= 7.0));
}

#[test]
fn a_chosen_interval_filters_and_is_closed() {
    let found = roots("sin(x)", Some((100.0, 110.0)));
    assert!(found.points.iter().all(|p| p.x >= 100.0 && p.x <= 110.0));
    assert!(!found.points.is_empty() && found.searched.is_none());
    let none = roots("x^2 + 1", Some((-5.0, 5.0)));
    assert!(none.points.is_empty() && none.complete);
}

#[test]
fn a_search_that_cannot_see_everything_says_so() {
    let found = roots("sin(1/x)", Some((-1.0, 1.0)));
    assert!(!found.complete);
}

#[test]
fn a_function_without_roots_over_the_whole_line_is_not_proof() {
    // Det numeriske søket over hele tallinja beviser ikke at det ikke finnes noen.
    let found = roots("floor(x) + 0.5", None);
    assert!(found.points.is_empty());
    // Uten definisjonsmengde trengs det et utsnitt.
    assert!(found.needs_view);
    let seen = roots_in("floor(x) + 0.5", (-20.0, 20.0));
    assert!(seen.points.is_empty() && seen.searched == Some((-20.0, 20.0)));
}
