//! `NLøsODE` med sluttverdi er et sted: typen, verdien, banen og grov/fin utregning.

use std::time::Duration;

use skolecas_geo::{Construction, DeferPolicy, GeoValue, ObjectId, ObjectKind, Point2};

fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn one(c: &mut Construction, text: &str) -> ObjectId {
    input(c, text)[0]
}

fn lines(c: &Construction, id: ObjectId) -> Vec<Vec<Point2>> {
    match c.value(id) {
        Some(GeoValue::Locus(lines)) => lines.clone(),
        other => panic!("ikke et sted: {other:?}"),
    }
}

fn number(c: &Construction, id: ObjectId) -> f64 {
    c.value(id).and_then(GeoValue::as_number).unwrap_or(f64::NAN)
}

#[test]
fn with_an_end_value_the_solution_is_a_locus_and_without_it_a_curve() {
    let mut c = Construction::new();
    let with = one(&mut c, "s = NLøsODE(y' = x - y; 0, 1, 3)");
    assert_eq!(c.get(with).unwrap().kind, ObjectKind::Locus);
    let first = &lines(&c, with)[0];
    assert!((first[0].x, first[0].y) == (0.0, 1.0));
    assert!((first.last().unwrap().x - 3.0).abs() < 1e-9);
    let without = one(&mut c, "t = NLøsODE(y' = x - y; 0, 1)");
    assert_eq!(c.get(without).unwrap().kind, ObjectKind::Curve);
}

#[test]
fn the_value_follows_the_exponential_and_a_graph_lookup_works() {
    let mut c = Construction::new();
    let s = one(&mut c, "s = NLøsODE(y' = y; 0, 1, 3)");
    for x in [0.0, 0.5, 1.0, 2.5, 3.0] {
        let v = one(&mut c, &format!("v = Verdi(s, {x})"));
        assert!((number(&c, v) - f64::exp(x)).abs() < 1e-4 * f64::exp(x), "x = {x}");
    }
    assert!(lines(&c, s)[0].len() > 240);
    // Inline, uten navn.
    let w = one(&mut c, "w = Verdi(NLøsODE(y' = y; 0, 1, 3), 2)");
    assert!((number(&c, w) - f64::exp(2.0)).abs() < 1e-4);
    // Mot venstre fra startpunktet.
    one(&mut c, "b = NLøsODE(y' = y; 0, 1, -2)");
    let back = one(&mut c, "u = Verdi(b, -1.5)");
    assert!((number(&c, back) - f64::exp(-1.5)).abs() < 1e-5);
    // Punktene som liste.
    let n = one(&mut c, "n = Antall(Punkter(s))");
    assert!(number(&c, n) > 240.0);
}

#[test]
fn the_curve_is_smooth_between_neighbouring_points() {
    let mut c = Construction::new();
    let s = one(&mut c, "s = NLøsODE(y' = y; 0, 1, 3)");
    let line = &lines(&c, s)[0];
    assert!(line.len() <= 4000, "{}", line.len());
    // Hver korde ligger nær kurven: midtpunktet av kordens ender er innenfor 1e-4 av høyden.
    let height = f64::exp(3.0) - 1.0;
    for w in line.windows(2) {
        let mid_x = f64::midpoint(w[0].x, w[1].x);
        let mid_y = f64::midpoint(w[0].y, w[1].y);
        assert!((mid_y - mid_x.exp()).abs() < 1e-4 * height, "x = {mid_x}");
    }
    // Største vinkelendring mellom nabokorder, med en rimelig skala (x og y i samme størrelsesorden).
    let scale = |p: &Point2| (p.x / 3.0, p.y / height);
    let mut worst: f64 = 0.0;
    for w in line.windows(3) {
        let (a, b, d) = (scale(&w[0]), scale(&w[1]), scale(&w[2]));
        let (u, v) = ((b.0 - a.0, b.1 - a.1), (d.0 - b.0, d.1 - b.1));
        let angle = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs();
        worst = worst.max(angle);
    }
    assert!(worst < 0.1, "{worst}");
}

#[test]
fn the_value_does_not_depend_on_the_view() {
    let mut c = Construction::new();
    let s = one(&mut c, "s = NLøsODE(y' = x - y; 0, 1, 3)");
    let before = lines(&c, s);
    c.set_search_view(Some((-100.0, 100.0)));
    input(&mut c, "k = 1");
    assert_eq!(lines(&c, s), before);
}

#[test]
fn a_point_on_the_solution_drags_along_it_and_a_line_cuts_it() {
    let mut c = Construction::new();
    input(&mut c, "s = NLøsODE(y' = y; 0, 1, 3)");
    let q = one(&mut c, "Q = PunktPå(s, 0.5)");
    let at = c.value(q).and_then(GeoValue::as_point).unwrap();
    assert!((at.y - at.x.exp()).abs() < 1e-3 * at.y, "{at:?}");
    c.drag_point(q, 2.0, 100.0).unwrap();
    let at = c.value(q).and_then(GeoValue::as_point).unwrap();
    assert!((at.y - at.x.exp()).abs() < 1e-3 * at.y, "{at:?}");
    assert!(at.x > 1.5, "{at:?}");
    one(&mut c, "g = Linje((0, 5), (1, 5))");
    let hit = input(&mut c, "Skjæring(s, g)");
    assert_eq!(hit.len(), 1);
    let found = c.value(hit[0]).and_then(GeoValue::as_point).unwrap();
    assert!((found.x - 5.0f64.ln()).abs() < 1e-3, "{found:?}");
}

#[test]
fn the_solution_through_a_point_follows_the_point_and_sliders() {
    let mut c = Construction::new();
    let a = one(&mut c, "a = 1");
    let p = one(&mut c, "A = (0, 1)");
    one(&mut c, "s = NLøsODE(y' = a y; A, 2)");
    c.set_number(a, -0.5).unwrap();
    let v = one(&mut c, "v = Verdi(s, 2)");
    assert!((number(&c, v) - (-1.0f64).exp()).abs() < 1e-4);
    c.drag_point(p, 0.0, 2.0).unwrap();
    assert!((number(&c, v) - 2.0 * (-1.0f64).exp()).abs() < 1e-4);
}

#[test]
fn a_gesture_gives_a_coarse_curve_and_release_the_fine_one() {
    let mut c = Construction::new();
    let a = one(&mut c, "a = 1");
    let s = one(&mut c, "s = NLøsODE(y' = a y; 0, 1, 3)");
    let fine = lines(&c, s)[0].len();
    assert!(!c.is_pending(s));
    c.begin_gesture(Some(DeferPolicy { budget: Duration::from_millis(4) }));
    c.set_number(a, 0.5).unwrap();
    assert!(c.is_pending(s));
    let coarse = lines(&c, s)[0].len();
    assert!(coarse < fine, "{coarse} {fine}");
    // Selv den grove følger løsningen.
    let end = lines(&c, s)[0].last().copied().unwrap();
    assert!((end.y - (1.5f64).exp()).abs() < 1e-2, "{end:?}");
    c.end_group();
    assert!(!c.is_pending(s));
    assert!(lines(&c, s)[0].len() >= fine - 50);
    let end = lines(&c, s)[0].last().copied().unwrap();
    assert!((end.y - (1.5f64).exp()).abs() < 1e-6, "{end:?}");
}

#[test]
fn old_definitions_open_with_the_new_type() {
    let mut c = Construction::new();
    input(&mut c, "k = 2");
    let s = one(&mut c, "s = NLøsODE(y' = k y; 0, 1, 1)");
    let t = one(&mut c, "t = Verdi(s, 1)");
    let again = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    let s2 = again.find("s").unwrap();
    assert_eq!(again.get(s2).unwrap().kind, ObjectKind::Locus);
    assert_eq!(again.value(s2), c.value(s));
    let t2 = again.find("t").unwrap();
    assert_eq!(again.value(t2), c.value(t));
}
