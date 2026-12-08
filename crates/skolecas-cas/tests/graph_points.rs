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
fn a_periodic_function_is_searched_in_the_view_and_gets_the_exact_members() {
    let found = roots_in("sin(x)", (-10.0, 10.0));
    assert_eq!(found.searched, Some((-10.0, 10.0)));
    assert!(!found.approximate);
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
    // 0, π og 2π.
    assert_eq!(found.points.len(), 3);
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

// Generelle løsninger med heltallsparameter: eksakte punkter, utsnittet velger bare hvilke.

use std::f64::consts::PI;

fn whole(wanted: Wanted, text: &str) -> skolecas_cas::GraphPoints {
    graph_points(wanted, &parse(text).unwrap(), "x", None)
}

#[test]
fn a_general_solution_gives_exact_points_in_any_view() {
    let all = whole(Wanted::Roots, "sin(x)");
    assert!(all.points.is_empty() && all.needs_view && !all.families.is_empty());
    let found = all.in_view((-7.0, 7.0));
    close(&xs(&found), &[-2.0 * PI, -PI, 0.0, PI, 2.0 * PI]);
    assert!(!found.approximate && found.complete && found.searched.is_none());
    assert!(found.points.iter().all(|p| p.y == 0.0 && p.kind.is_none()));
    // Et annet utsnitt gir andre punkter fra den samme løsningen.
    let other = all.in_view((100.0, 110.0));
    close(&xs(&other), &[32.0 * PI, 33.0 * PI, 34.0 * PI, 35.0 * PI]);
    assert!(!other.approximate);
}

#[test]
fn a_general_solution_with_two_branches_and_a_shift() {
    let found = whole(Wanted::Roots, "2sin(x) - 1").in_view((0.0, 7.0));
    close(&xs(&found), &[PI / 6.0, 5.0 * PI / 6.0, PI / 6.0 + 2.0 * PI]);
    assert!(!found.approximate);
}

#[test]
fn maxima_and_minima_of_a_periodic_function_are_exact_and_typed() {
    let all = whole(Wanted::Extrema, "sin(x)");
    assert!(all.needs_view && all.points.is_empty());
    let found = all.in_view((-7.0, 7.0));
    close(&xs(&found), &[-3.0 * PI / 2.0, -PI / 2.0, PI / 2.0, 3.0 * PI / 2.0]);
    let kinds: Vec<_> = found.points.iter().map(|p| p.kind.unwrap()).collect();
    use skolecas_cas::PointKind::{Maximum as Top, Minimum as Bottom};
    assert_eq!(kinds, [Top, Bottom, Top, Bottom]);
    let ys: Vec<f64> = found.points.iter().map(|p| p.y).collect();
    close(&ys, &[1.0, -1.0, 1.0, -1.0]);
    assert!(!found.approximate);
}

#[test]
fn a_periodic_function_without_extrema_is_an_exact_empty_answer() {
    // `x + sin(x)` stiger: `f' = 1 + cos(x)` er null i terrassepunkter, ikke topp eller bunn.
    let found = whole(Wanted::Extrema, "x + sin(x)");
    assert!(found.points.is_empty() && found.complete && !found.needs_view);
}

#[test]
fn without_an_exact_form_the_view_is_searched_numerically_and_marked() {
    let all = whole(Wanted::Roots, "x + e^x");
    assert!(all.families.is_empty());
    let found = roots_in("x + e^x", (-5.0, 5.0));
    assert!(found.approximate && found.searched == Some((-5.0, 5.0)));
    assert_eq!(found.points.len(), 1);
}

#[test]
fn a_closed_domain_gives_the_finite_list_exactly() {
    let f = parse("f(x) := sin(x), 0 <= x <= 2π").unwrap();
    let found = graph_points(Wanted::Roots, &f, "x", None);
    close(&xs(&found), &[0.0, PI, 2.0 * PI]);
    assert!(!found.approximate && found.complete);
    let tops = graph_points(Wanted::Extrema, &f, "x", None);
    assert!(!tops.approximate);
}

#[test]
fn a_zoomed_out_view_is_capped_around_its_middle() {
    let found = whole(Wanted::Roots, "sin(x)").in_view((-1e6, 1e6));
    assert_eq!(found.points.len(), skolecas_cas::MAX_FAMILY_POINTS);
    assert!(!found.complete);
    assert!(found.points.iter().all(|p| p.x.abs() < 200.0));
}

#[test]
fn a_half_open_domain_gives_families_limited_in_k_and_exact_points_in_any_view() {
    let f = parse("f(x) := sin(x), x >= 0").unwrap();
    let all = graph_points(Wanted::Roots, &f, "x", None);
    assert!(all.needs_view && all.points.is_empty() && !all.families.is_empty());
    assert_eq!(all.families[0].low, Some(0));
    let found = all.in_view((-10.0, 7.0));
    assert!(!found.approximate && found.searched.is_none());
    // 0, π, 2π; ingenting for x < 0.
    close(&xs(&found), &[0.0, std::f64::consts::PI, 2.0 * std::f64::consts::PI]);
    let tops = graph_points(Wanted::Extrema, &f, "x", None).in_view((-10.0, 7.0));
    // π/2 er en topp og 3π/2 en bunn; ingenting under null.
    assert_eq!(tops.points.len(), 2);
    assert!(tops.points.iter().all(|p| p.x >= 0.0) && !tops.approximate);
}

#[test]
fn a_domain_with_two_ends_still_gives_the_finite_list() {
    let f = parse("f(x) := sin(x), 0 <= x <= 7").unwrap();
    let found = graph_points(Wanted::Roots, &f, "x", None);
    assert!(found.families.is_empty() && !found.approximate);
    close(&xs(&found), &[0.0, std::f64::consts::PI, 2.0 * std::f64::consts::PI]);
}
