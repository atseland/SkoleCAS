//! Et sted som bane: punkt på stedet, dra langs, skjæring og lagring.

use skolecas_geo::{Construction, GeoValue, ObjectId, Point2};

fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn one(c: &mut Construction, text: &str) -> ObjectId {
    input(c, text)[0]
}

fn point(c: &Construction, id: ObjectId) -> Point2 {
    c.value(id).and_then(GeoValue::as_point).unwrap_or_else(|| panic!("ikke et punkt: {id:?}"))
}

/// Parabelen `y = x²` for `x` fra -5 til 5 som sted.
fn parabola(c: &mut Construction) -> ObjectId {
    input(c, "a = 1");
    one(c, "P = (a, a^2)");
    one(c, "s = GeometriskSted(P, a)")
}

fn xs(c: &Construction, ids: &[ObjectId]) -> Vec<f64> {
    ids.iter().map(|id| point(c, *id).x).collect()
}

#[test]
fn a_point_on_a_locus_stays_on_it_and_follows_arc_length() {
    let mut c = Construction::new();
    let s = parabola(&mut c);
    let q = one(&mut c, "Q = PunktPå(s, 0.5)");
    // Midt i buelengden på en symmetrisk kurve.
    assert!(point(&c, q).x.abs() < 1e-6, "{:?}", point(&c, q));
    let ends = [one(&mut c, "R = PunktPå(s, 0)"), one(&mut c, "T = PunktPå(s, 1)")];
    assert!((point(&c, ends[0]).x + 5.0).abs() < 1e-9);
    assert!((point(&c, ends[1]).x - 5.0).abs() < 1e-9);
    let locus = c.value(s).unwrap().clone();
    assert!(locus.distance_to(point(&c, q)).unwrap() < 1e-9);
}

#[test]
fn dragging_a_point_projects_it_onto_the_locus() {
    let mut c = Construction::new();
    let s = parabola(&mut c);
    let q = one(&mut c, "Q = PunktPå(s, 0.5)");
    c.drag_point(q, 2.0, 0.0).unwrap();
    let at = point(&c, q);
    let locus = c.value(s).unwrap().clone();
    assert!(locus.distance_to(at).unwrap() < 1e-9, "{at:?}");
    // Nærmeste punkt på kurven til (2, 0) ligger på høyre side av bunnen.
    assert!(at.x > 0.0 && at.x < 2.0, "{at:?}");
    // Dra langs: videre utover.
    c.drag_point(q, 4.0, 100.0).unwrap();
    let further = point(&c, q);
    assert!(further.x > at.x);
    assert!(locus.distance_to(further).unwrap() < 1e-9);
}

#[test]
fn a_point_on_a_locus_survives_save_and_open() {
    let mut c = Construction::new();
    parabola(&mut c);
    let q = one(&mut c, "Q = PunktPå(s, 0.75)");
    one(&mut c, "g = Linje((0, 4), (1, 4))");
    let hit = input(&mut c, "Skjæring(s, g)");
    assert_eq!(hit.len(), 2);
    let before = (point(&c, q), xs(&c, &hit));
    let again = Construction::import(&c.export().unwrap(), Vec::new()).unwrap();
    let find = |name: &str| again.find(name).unwrap();
    assert_eq!(point(&again, find("Q")), before.0);
    let s2 = find("s");
    assert!(matches!(again.value(s2), Some(GeoValue::Locus(_))));
    let found: Vec<f64> = again
        .objects()
        .filter(|o| o.kind == skolecas_geo::ObjectKind::Point && o.name != "Q" && o.name != "P")
        .filter_map(|o| o.value.as_point().map(|p| p.x))
        .collect();
    for want in &before.1 {
        assert!(found.iter().any(|x| (x - want).abs() < 1e-12), "{want} i {found:?}");
    }
}

#[test]
fn intersections_are_numbered_from_the_left() {
    let mut c = Construction::new();
    parabola(&mut c);
    one(&mut c, "g = Linje((0, 4), (1, 4))");
    let left = one(&mut c, "A = Skjæring(s, g, 1)");
    let right = one(&mut c, "B = Skjæring(s, g, 2)");
    assert!((point(&c, left).x + 2.0).abs() < 0.01, "{:?}", point(&c, left));
    assert!((point(&c, right).x - 2.0).abs() < 0.01, "{:?}", point(&c, right));
    // Samme nummer uansett rekkefølgen på argumentene.
    let swapped = one(&mut c, "C = Skjæring(g, s, 1)");
    assert_eq!(point(&c, swapped), point(&c, left));
    // Et tredje finnes ikke.
    let expr = c.parse("D = Skjæring(s, g, 3)").unwrap();
    if let Ok(ids) = c.input(expr) {
        assert_eq!(c.value(ids[0]), Some(&GeoValue::Undefined));
    }
}

#[test]
fn a_locus_meets_functions_circles_and_other_loci() {
    let mut c = Construction::new();
    parabola(&mut c);
    // Funksjon: x² = x + 2 gir x = -1 og x = 2.
    one(&mut c, "f(x) = x + 2");
    let both = input(&mut c, "Skjæring(s, f)");
    let mut found = xs(&c, &both);
    found.sort_by(f64::total_cmp);
    assert_eq!(found.len(), 2);
    assert!((found[0] + 1.0).abs() < 1e-6 && (found[1] - 2.0).abs() < 1e-6, "{found:?}");
    let first = one(&mut c, "A = Skjæring(s, f, 1)");
    assert!((point(&c, first).x + 1.0).abs() < 1e-6);

    // Sirkel: x² + y² = 4 møter parabelen i y = (-1 + √17)/2.
    one(&mut c, "c = Sirkel((0, 0), 2)");
    let circle = input(&mut c, "Skjæring(s, c)");
    assert_eq!(circle.len(), 2);
    let want = ((17.0f64).sqrt() - 1.0) / 2.0;
    assert!((point(&c, circle[0]).y - want).abs() < 0.01, "{:?}", point(&c, circle[0]));
    assert!(point(&c, circle[0]).x < point(&c, circle[1]).x);

    // Et annet sted: x² = 4 - x² gir x = ±√2.
    input(&mut c, "b = 1");
    one(&mut c, "R = (b, 4 - b^2)");
    let t = one(&mut c, "t = GeometriskSted(R, b)");
    let _ = t;
    let loci = input(&mut c, "Skjæring(s, t)");
    assert_eq!(loci.len(), 2);
    let mut xs = xs(&c, &loci);
    xs.sort_by(f64::total_cmp);
    assert!((xs[0] + 2.0f64.sqrt()).abs() < 0.01 && (xs[1] - 2.0f64.sqrt()).abs() < 0.01, "{xs:?}");
}

#[test]
fn a_locus_cannot_be_moved_by_transformations() {
    let mut c = Construction::new();
    parabola(&mut c);
    let expr = c.parse("u = Speil(s, (0, 0))").unwrap();
    let made = c.input(expr);
    assert!(made.is_err() || matches!(c.value(made.unwrap()[0]), Some(GeoValue::Undefined)));
}

#[test]
fn a_polyline_meets_a_function_at_a_touch_but_not_at_a_pole() {
    let mut c = Construction::new();
    // Berøring: x² mot en polylinje langs x-aksen.
    one(&mut c, "f(x) = x^2");
    one(&mut c, "s = Polylinje({(-1, 0), (0, 0), (1, 0)})");
    let touch = input(&mut c, "Skjæring(s, f)");
    assert_eq!(touch.len(), 1, "{:?}", xs(&c, &touch));
    assert!(point(&c, touch[0]).x.abs() < 1e-6);
    // Berøring midt i et stykke.
    one(&mut c, "t = Polylinje({(-1, 0), (1, 0)})");
    let inside = input(&mut c, "Skjæring(t, f)");
    assert_eq!(inside.len(), 1, "{:?}", xs(&c, &inside));
    assert!(point(&c, inside[0]).x.abs() < 1e-6);
    // Pol: 1/x skifter fortegn ved x = 0, men møter ikke y = -0.4x.
    one(&mut c, "g(x) = 1 / x");
    one(&mut c, "u = Polylinje({(-0.5, 0.2), (0.5, -0.2)})");
    let none = c.parse("Skjæring(u, g)").unwrap();
    assert!(c.input(none).is_err());
    // Mens y = x møter den i ±1.
    one(&mut c, "v = Polylinje({(-2, -2), (0, 0), (2, 2)})");
    let both = input(&mut c, "Skjæring(v, g)");
    let mut found = xs(&c, &both);
    found.sort_by(f64::total_cmp);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!((found[0] + 1.0).abs() < 1e-6 && (found[1] - 1.0).abs() < 1e-6, "{found:?}");
}
