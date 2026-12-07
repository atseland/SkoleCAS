//! CAS eier nullpunkter, ekstremalpunkter og skjæringer: grafen, algebrafeltet og skjermleseren
//! får det samme svaret som CAS-kommandoene.

mod common;

use skolecas_cas::{Wanted, graph_points};
use skolecas_expr::parse;
use skolecas_geo::{Construction, ObjectId};

fn add(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * b.abs().max(1.0)
}

#[test]
fn the_extremum_of_a_function_with_a_domain_ends_where_the_domain_does() {
    let mut c = Construction::new();
    add(&mut c, "f(x) := (5 - x)*(200 - 100*0.8^x), 0 <= x < 5");
    let made = add(&mut c, "Ekstremalpunkt(f)");
    let points: Vec<_> = made.iter().map(|id| common::point(&c, *id)).collect();
    // Det lukkede endepunktet x = 0 er et ekstremalpunkt.
    assert!(points.iter().any(|p| near(p.x, 0.0) && near(p.y, 500.0)), "{points:?}");
    // Det åpne endepunktet x = 5 er aldri et punkt.
    assert!(points.iter().all(|p| p.x < 5.0), "{points:?}");
    // Den indre topp- eller bunnen er CAS' svar på samme spørsmål.
    let f = parse("(5 - x)*(200 - 100*0.8^x)").unwrap();
    let engine = graph_points(Wanted::Extrema, &f, "x", Some((0.0, 4.999)));
    for found in engine.points.iter().filter(|p| p.x > 1e-9) {
        assert!(points.iter().any(|p| near(p.x, found.x) && near(p.y, found.y)));
    }
}

#[test]
fn graph_intersections_are_exact_like_the_cas_row() {
    let mut c = Construction::new();
    add(&mut c, "f(x) = x^2");
    add(&mut c, "g(x) = x + 2");
    let made = add(&mut c, "GrafSkjæring(f, g)");
    let mut found: Vec<_> = made.iter().map(|id| common::point(&c, *id)).collect();
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(found.len(), 2);
    common::assert_near(found[0].x, -1.0);
    common::assert_near(found[0].y, 1.0);
    common::assert_near(found[1].x, 2.0);
    common::assert_near(found[1].y, 4.0);
    // Samme svar som CAS-raden på differansen.
    let d = parse("x^2 - (x + 2)").unwrap();
    let engine = graph_points(Wanted::Roots, &d, "x", None);
    let xs: Vec<f64> = engine.points.iter().map(|p| p.x).collect();
    assert_eq!(xs.len(), 2);
    assert!(near(xs[0], -1.0) && near(xs[1], 2.0));
    assert!(!engine.approximate && engine.complete);
}

#[test]
fn the_description_and_the_points_use_the_same_search() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) = x^3 - 3x")[0];
    let features = c.graph_features(f, None).expect("en graf");
    let roots = add(&mut c, "Nullpunkt(f)");
    let extrema = add(&mut c, "Ekstremalpunkt(f)");
    let xs: Vec<f64> = roots.iter().map(|id| common::point(&c, *id).x).collect();
    assert_eq!(xs.len(), features.zeros.len());
    assert!(xs.iter().zip(&features.zeros).all(|(a, b)| near(*a, *b)));
    assert_eq!(extrema.len(), features.turning.len());
    assert!(features.zeros_complete && features.turning_complete && !features.approximate);
    // Toppunktet kommer før bunnpunktet langs x i `x^3 - 3x`.
    let maximum = features.turning.iter().find(|t| t.maximum).unwrap();
    assert!(near(maximum.at.x, -1.0) && near(maximum.at.y, 2.0));
}

#[test]
fn a_numeric_answer_says_so() {
    let mut c = Construction::new();
    add(&mut c, "f(x) = sin(x)");
    let first = add(&mut c, "Nullpunkt(f)")[0];
    // Periodisk: søket er numerisk og avgrenset.
    assert!(c.get(first).unwrap().search_approximate());
    assert_eq!(c.search_limit(first), Some((-20.0, 20.0)));
    // Et polynom er eksakt.
    add(&mut c, "g(x) = x^2 - 2");
    let exact = add(&mut c, "Nullpunkt(g)")[0];
    assert!(!c.get(exact).unwrap().search_approximate());
}
