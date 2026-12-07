//! `Polylinje(liste)`, `Verdi(sted, x)` og `Punkter(sted)`: steder fra uttrykk.

use skolecas_geo::{Construction, GeoValue, ObjectId, ObjectKind, Point2};

fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn one(c: &mut Construction, text: &str) -> ObjectId {
    input(c, text)[0]
}

fn fails(c: &mut Construction, text: &str) -> String {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    match c.input(expr) {
        Ok(_) => panic!("{text} skulle feilet"),
        Err(e) => e.to_string(),
    }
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

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

#[test]
fn a_polyline_from_a_written_list_and_from_a_named_list() {
    let mut c = Construction::new();
    let s = one(&mut c, "s = Polylinje({(1, 2), (3, 4), (5, 1)})");
    assert_eq!(c.get(s).unwrap().kind, ObjectKind::Locus);
    assert_eq!(lines(&c, s), vec![vec![p(1.0, 2.0), p(3.0, 4.0), p(5.0, 1.0)]]);
    input(&mut c, "l = {(0, 0), (1, 1), (2, 4)}");
    let t = one(&mut c, "t = Polylinje(l)");
    assert_eq!(lines(&c, t), vec![vec![p(0.0, 0.0), p(1.0, 1.0), p(2.0, 4.0)]]);
}

#[test]
fn a_polyline_follows_the_objects_in_its_list() {
    let mut c = Construction::new();
    let a = one(&mut c, "A = (0, 0)");
    input(&mut c, "B = (2, 2)");
    let s = one(&mut c, "s = Polylinje({A, B, (4, 0)})");
    c.drag_point(a, -1.0, 3.0).unwrap();
    assert_eq!(lines(&c, s)[0][0], p(-1.0, 3.0));
}

#[test]
fn an_undefined_point_splits_the_polyline_into_branches() {
    let mut c = Construction::new();
    input(&mut c, "a = 1");
    let s = one(&mut c, "s = Polylinje({(0, 0), (1, 1), (2, 1 / (a - 1)), (3, 3), (4, 2)})");
    assert_eq!(lines(&c, s), vec![vec![p(0.0, 0.0), p(1.0, 1.0)], vec![p(3.0, 3.0), p(4.0, 2.0)]]);
}

#[test]
fn only_points_make_a_polyline() {
    let mut c = Construction::new();
    assert!(fails(&mut c, "s = Polylinje({1, 2, 3})").contains("punkter"));
}

#[test]
fn a_point_on_a_polyline_and_intersections_work() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(0, 0), (4, 0), (4, 4)})");
    let q = one(&mut c, "Q = PunktPå(s, 0.5)");
    let at = c.value(q).and_then(GeoValue::as_point).unwrap();
    assert!(at.coincides(p(4.0, 0.0)), "{at:?}");
    one(&mut c, "g = Linje((0, 2), (1, 2))");
    let hit = input(&mut c, "Skjæring(s, g)");
    assert_eq!(hit.len(), 1);
    let found = c.value(hit[0]).and_then(GeoValue::as_point).unwrap();
    assert!(found.coincides(p(4.0, 2.0)), "{found:?}");
}

#[test]
fn a_polyline_survives_save_and_open() {
    let mut c = Construction::new();
    input(&mut c, "A = (0, 0)");
    let s = one(&mut c, "s = Polylinje({A, (1, 2), (3, 1)})");
    one(&mut c, "Q = PunktPå(s, 0.25)");
    let before = lines(&c, s);
    let again = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    let s2 = again.find("s").unwrap();
    assert_eq!(lines(&again, s2), before);
    assert_eq!(again.get(s2).unwrap().kind, ObjectKind::Locus);
}

#[test]
fn value_at_interpolates_between_neighbours() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(0, 0), (2, 4), (6, 0)})");
    let inside = one(&mut c, "v = Verdi(s, 1)");
    assert_eq!(number(&c, inside), 2.0);
    // Ved knekkpunktet er verdien punktets egen y.
    let kink = one(&mut c, "k = Verdi(s, 2)");
    assert_eq!(number(&c, kink), 4.0);
    let down = one(&mut c, "w = Verdi(s, 5)");
    assert_eq!(number(&c, down), 1.0);
    let end = one(&mut c, "r = Verdi(s, 6)");
    assert_eq!(number(&c, end), 0.0);
}

#[test]
fn value_at_works_for_a_decreasing_curve_and_follows_x_of_a_point() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(4, 0), (2, 2), (0, 8)})");
    let a = one(&mut c, "A = (1, 0)");
    let v = one(&mut c, "v = Verdi(s, x(A))");
    assert_eq!(number(&c, v), 5.0);
    c.drag_point(a, 3.0, 0.0).unwrap();
    assert_eq!(number(&c, v), 1.0);
}

#[test]
fn value_outside_the_range_is_undefined_and_explained_on_input() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(0, 0), (2, 4)})");
    assert!(fails(&mut c, "v = Verdi(s, 3)").contains("x = 3"));
    // Flyttes punktet ut av området etterpå, blir verdien udefinert uten feil.
    let a = one(&mut c, "A = (1, 0)");
    let v = one(&mut c, "v = Verdi(s, x(A))");
    c.drag_point(a, 10.0, 0.0).unwrap();
    assert!(number(&c, v).is_nan());
}

#[test]
fn value_at_rejects_curves_that_are_not_graphs() {
    let mut c = Construction::new();
    input(&mut c, "up = Polylinje({(0, 0), (1, 1), (0, 2)})");
    assert!(fails(&mut c, "v = Verdi(up, 0.5)").contains("ikke en graf"));
    input(&mut c, "vertical = Polylinje({(1, 0), (1, 2)})");
    assert!(fails(&mut c, "v = Verdi(vertical, 1)").contains("ikke en graf"));
    // Grener som overlapper i x.
    input(&mut c, "two = Polylinje({(0, 0), (4, 0), (1, 1), (3, 1)})");
    // (1,1)-(3,1) er en gren bare om et punkt er udefinert; her er det én gren som vender.
    assert!(fails(&mut c, "v = Verdi(two, 2)").contains("ikke en graf"));
    input(&mut c, "a = 1");
    input(&mut c, "over = Polylinje({(0, 0), (4, 0), (2, 1 / (a - 1)), (1, 1), (3, 1)})");
    assert!(fails(&mut c, "v = Verdi(over, 2)").contains("ikke en graf"));
}

#[test]
fn branches_in_separate_x_ranges_are_a_graph_with_gaps() {
    let mut c = Construction::new();
    input(&mut c, "a = 1");
    input(&mut c, "s = Polylinje({(0, 0), (1, 1), (2, 1 / (a - 1)), (3, 3), (4, 2)})");
    let v = one(&mut c, "v = Verdi(s, 3.5)");
    assert_eq!(number(&c, v), 2.5);
    assert!(fails(&mut c, "w = Verdi(s, 2)").contains("x = 2"));
}

#[test]
fn points_of_a_locus_as_a_list() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(0, 1), (1, 3), (2, 5)})");
    let l = one(&mut c, "l = Punkter(s)");
    match c.value(l) {
        Some(GeoValue::List(items)) => {
            let points: Vec<_> = items.iter().filter_map(GeoValue::as_point).collect();
            assert_eq!(points, vec![p(0.0, 1.0), p(1.0, 3.0), p(2.0, 5.0)]);
        }
        other => panic!("{other:?}"),
    }
    // Og det er fortsatt `Punkter(xer, yer)`.
    let m = one(&mut c, "m = Punkter({1, 2}, {3, 4})");
    assert!(matches!(c.value(m), Some(GeoValue::List(items)) if items.len() == 2));
}

#[test]
fn points_of_a_geometric_locus_and_regression_on_them() {
    let mut c = Construction::new();
    input(&mut c, "a = 1");
    input(&mut c, "P = (a, 2 a + 1)");
    one(&mut c, "s = GeometriskSted(P, a)");
    let l = one(&mut c, "l = Punkter(s)");
    assert!(matches!(c.value(l), Some(GeoValue::List(items)) if items.len() > 10));
    let f = one(&mut c, "f = RegLin(Punkter(s))");
    let x2 = c.eval_function(f, &[2.0]).unwrap();
    assert!((x2 - 5.0).abs() < 1e-6, "{x2}");
}

#[test]
fn regression_on_the_points_of_a_polyline() {
    let mut c = Construction::new();
    input(&mut c, "s = Polylinje({(0, 1), (1, 3), (2, 5), (3, 7)})");
    let f = one(&mut c, "f = RegLin(Punkter(s))");
    assert!((c.eval_function(f, &[10.0]).unwrap() - 21.0).abs() < 1e-6);
}

#[test]
fn value_at_of_an_inline_polyline_and_a_sequence_of_values() {
    let mut c = Construction::new();
    let v = one(&mut c, "v = Verdi(Polylinje({(0, 0), (4, 8)}), 1)");
    assert_eq!(number(&c, v), 2.0);
    input(&mut c, "s = Polylinje({(0, 0), (4, 8)})");
    let l = one(&mut c, "l = Følge(Verdi(s, k); 0 <= k <= 4)");
    match c.value(l) {
        Some(GeoValue::List(items)) => {
            let ys: Vec<f64> = items.iter().filter_map(GeoValue::as_number).collect();
            assert_eq!(ys, vec![0.0, 2.0, 4.0, 6.0, 8.0]);
        }
        other => panic!("{other:?}"),
    }
}
