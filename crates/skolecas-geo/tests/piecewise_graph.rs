//! Delt forskrift i grafen: hver bit tegnes bare på sitt intervall med ringer i endene, og punktsøket
//! gjelder per bit innenfor bitens betingelse.

use skolecas_geo::{Construction, GraphEnd, ObjectId, Viewport};

const ABS_LIKE: &str = "f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1";

fn view() -> Viewport {
    Viewport { xmin: -4.0, xmax: 4.0, ymin: -4.0, ymax: 4.0, px_width: 800.0, px_height: 800.0 }
}

fn add(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn end(x: f64, y: f64, closed: bool) -> GraphEnd {
    GraphEnd { x, y, closed }
}

fn same(found: &[GraphEnd], want: &[GraphEnd]) {
    assert_eq!(found.len(), want.len(), "{found:?} != {want:?}");
    for w in want {
        let hit = found
            .iter()
            .any(|f| (f.x - w.x).abs() < 1e-9 && (f.y - w.y).abs() < 1e-9 && f.closed == w.closed);
        assert!(hit, "{w:?} mangler i {found:?}");
    }
}

#[test]
fn each_piece_is_drawn_only_on_its_interval() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := x, x < -1; 3, 0 < x <= 2");
    let lines = c.curves(f, &view());
    assert_eq!(lines.len(), 2, "to biter gir to linjer");
    let range = |l: &Vec<(f64, f64)>| {
        (
            l.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
            l.iter().map(|p| p.0).fold(-1e9, f64::max),
        )
    };
    let (a, b) = (range(&lines[0]), range(&lines[1]));
    assert!(a.0 <= -3.9 && a.1 <= -1.0 + 1e-9, "{a:?}");
    assert!(b.0 >= 0.0 && b.1 <= 2.0 + 1e-9 && b.1 > 1.9, "{b:?}");
    // Hullet mellom -1 og 0 tegnes ikke.
    assert!(lines.iter().flatten().all(|p| !(p.0 > -1.0 + 1e-9 && p.0 < -1e-9)));
}

#[expect(clippy::float_cmp, reason = "en konstant bit har nøyaktig samme y overalt")]
#[test]
fn a_jump_has_no_vertical_stroke() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := 0, x < 1; 3, x >= 1");
    let lines = c.curves(f, &view());
    assert_eq!(lines.len(), 2);
    // Alle punkter i en linje har samme høyde: ingen strek mellom nivåene.
    for line in &lines {
        assert!(line.iter().all(|p| p.1 == line[0].1), "{line:?}");
    }
}

#[test]
fn closed_ends_are_filled_and_open_ends_are_open() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := 0, x < 1; 3, x >= 1");
    same(&c.graph_ends(f, &view()), &[end(1.0, 0.0, false), end(1.0, 3.0, true)]);
}

#[test]
fn a_continuous_transition_gets_no_marker() {
    let mut c = Construction::new();
    let f = add(&mut c, ABS_LIKE);
    // Overgangene i -1 og 1 er sammenhengende: verken ring eller prikk (brukerens valg).
    assert!(c.graph_ends(f, &view()).is_empty());
    // Et sprang beholder begge markeringene.
    let g = add(&mut c, "g(x) := 0, x < 1; 3, x >= 1");
    same(&c.graph_ends(g, &view()), &[end(1.0, 0.0, false), end(1.0, 3.0, true)]);
}

#[test]
fn one_piece_with_a_condition_gets_the_same_rings() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := x^2, 0 <= x < 3");
    same(&c.graph_ends(f, &view()), &[end(0.0, 0.0, true), end(3.0, 9.0, false)]);
    let g = add(&mut c, "g(x) := x^2");
    assert!(c.graph_ends(g, &view()).is_empty());
}

#[test]
fn ends_outside_the_view_are_left_out() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := 1, x < 10; 2, x >= 10");
    assert!(c.graph_ends(f, &view()).is_empty());
}

#[test]
fn the_value_of_f_at_a_picks_the_piece() {
    let mut c = Construction::new();
    let f = add(&mut c, ABS_LIKE);
    assert_eq!(c.eval_function(f, &[-2.0]), Some(3.0));
    assert_eq!(c.eval_function(f, &[0.0]), Some(1.0));
    assert_eq!(c.eval_function(f, &[-1.0]), Some(0.0));
    assert_eq!(c.eval_function(f, &[2.0]), Some(3.0));
}

#[test]
fn zeros_and_turning_points_are_found_per_piece() {
    let mut c = Construction::new();
    let f = add(&mut c, ABS_LIKE);
    let features = c.graph_features(f, None).expect("en graf");
    assert_eq!(features.zeros.len(), 2, "{:?}", features.zeros);
    assert!((features.zeros[0] + 1.0).abs() < 1e-9 && (features.zeros[1] - 1.0).abs() < 1e-9);
    // Toppen i 0 og knekkene i -1 og 1 er bunnpunkter.
    let turning: Vec<(f64, f64, bool)> =
        features.turning.iter().map(|t| (t.at.x, t.at.y, t.maximum)).collect();
    assert_eq!(turning.len(), 3, "{turning:?}");
    let has = |x: f64, y: f64, max: bool| {
        turning.iter().any(|t| (t.0 - x).abs() < 1e-9 && (t.1 - y).abs() < 1e-9 && t.2 == max)
    };
    assert!(has(-1.0, 0.0, false) && has(0.0, 1.0, true) && has(1.0, 0.0, false), "{turning:?}");
    assert!(features.zeros_complete && features.turning_complete);
}

#[test]
fn a_knot_the_function_rises_through_is_no_extremum() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := x, x < 1; 2x - 1, x >= 1");
    let features = c.graph_features(f, None).expect("en graf");
    assert!(features.zeros.len() == 1 && features.zeros[0].abs() < 1e-9, "{:?}", features.zeros);
    assert!(features.turning.is_empty(), "{:?}", features.turning);
}

#[test]
fn a_hole_in_the_domain_gives_no_points() {
    let mut c = Construction::new();
    let f = add(&mut c, "f(x) := x, x < -1; x, x > 1");
    let features = c.graph_features(f, None).expect("en graf");
    assert!(features.zeros.is_empty(), "{:?}", features.zeros);
}

#[test]
fn intersections_are_found_per_piece_within_the_condition() {
    let mut c = Construction::new();
    let _f = add(&mut c, ABS_LIKE);
    add(&mut c, "g(x) := 0.5");
    let expr = c.parse("Skjæring(f, g)").unwrap();
    let found = c.input(expr).unwrap().len();
    // 1 - x^2 = 0.5 gir to punkter i midtbiten; x^2 - 1 = 0.5 gir to i ytterbitene.
    assert_eq!(found, 4);
}
