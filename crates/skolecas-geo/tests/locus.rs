//! Geometrisk sted: sampling, driverne, bildebudsjettet og lagringsformen.

use std::time::Duration;

use skolecas_geo::{Construction, DeferPolicy, GeoValue, ObjectId, Point2};

fn input(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn inputs(c: &mut Construction, texts: &[&str]) -> Vec<ObjectId> {
    texts.iter().map(|t| input(c, t)).collect()
}

fn lines(c: &Construction, id: ObjectId) -> &[Vec<Point2>] {
    match c.value(id) {
        Some(GeoValue::Locus(lines)) => lines,
        other => panic!("ikke et sted: {other:?}"),
    }
}

fn points(c: &Construction, id: ObjectId) -> Vec<Point2> {
    lines(c, id).iter().flatten().copied().collect()
}

/// Midtpunktet mellom `B` og et punkt på sirkelen om origo med radius 2.
fn circle_setup(c: &mut Construction) -> (ObjectId, ObjectId, ObjectId) {
    let ids = inputs(
        c,
        &[
            "O = (0, 0)",
            "c = Sirkel(O, 2)",
            "A = PunktPå(c, 1)",
            "B = (4, 0)",
            "M = Midtpunkt(A, B)",
            "s = GeometriskSted(M, A)",
        ],
    );
    (ids[2], ids[3], ids[5])
}

fn assert_circle(found: &[Point2], center: Point2, radius: f64) {
    assert!(found.len() > 100, "bare {} punkter", found.len());
    for p in found {
        assert!((p.distance(center) - radius).abs() < 1e-9, "{p:?}");
    }
    // Hele veien rundt: ingen hull større enn korden kurven samples med.
    for w in found.windows(2) {
        assert!(w[0].distance(w[1]) < 0.15 * radius, "hull mellom {:?} og {:?}", w[0], w[1]);
    }
}

#[test]
fn the_locus_of_a_midpoint_on_a_circle_is_a_circle() {
    let mut c = Construction::new();
    let (a, b, s) = circle_setup(&mut c);
    assert_circle(&points(&c, s), Point2::new(2.0, 0.0), 1.0);
    assert_eq!(lines(&c, s).len(), 1);

    // Driveren flyttes: kurven er den samme.
    let before = points(&c, s);
    c.drag_point(a, 0.0, -2.0).unwrap();
    assert_eq!(points(&c, s), before);

    // Et annet punkt flyttes: kurven følger med.
    c.drag_point(b, 0.0, 6.0).unwrap();
    assert_circle(&points(&c, s), Point2::new(0.0, 3.0), 1.0);
    assert!(c.undo());
    assert_circle(&points(&c, s), Point2::new(2.0, 0.0), 1.0);
    assert!(c.redo());
    assert_circle(&points(&c, s), Point2::new(0.0, 3.0), 1.0);
}

#[test]
fn a_slider_drives_the_locus_between_its_bounds() {
    let mut c = Construction::new();
    let ids = inputs(&mut c, &["a = 1", "P = (a, a^2)", "s = GeometriskSted(P, a)"]);
    let found = points(&c, ids[2]);
    assert!(found.iter().all(|p| (p.y - p.x * p.x).abs() < 1e-9));
    assert!((found[0].x + 5.0).abs() < 1e-9 && (found[found.len() - 1].x - 5.0).abs() < 1e-9);
    // Glideren selv flytter ikke kurven.
    c.set_number(ids[0], 3.0).unwrap();
    assert_eq!(points(&c, ids[2]), found);
}

#[test]
fn lines_and_segments_can_carry_the_driver() {
    let mut c = Construction::new();
    let ids = inputs(
        &mut c,
        &[
            "A = (0, 0)",
            "B = (2, 0)",
            "g = Linje(A, B)",
            "D = PunktPå(g, 0.5)",
            "E = (x(D), x(D)^2/4)",
            "s = GeometriskSted(E, D)",
            "h = Linjestykke(A, B)",
            "F = PunktPå(h, 0.5)",
            "G = (x(F), 1)",
            "t = GeometriskSted(G, F)",
        ],
    );
    let parabola = points(&c, ids[5]);
    assert!(parabola.iter().all(|p| (p.y - p.x * p.x / 4.0).abs() < 1e-7 * (1.0 + p.y.abs())));
    let reach = parabola.iter().map(|p| p.x).fold(0.0, f64::max);
    assert!(reach > 100.0, "linjen samples langt ut, ikke bare til {reach}");
    let straight = points(&c, ids[9]);
    let (low, high) =
        straight.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.x), h.max(p.x)));
    assert_eq!((low, high), (0.0, 2.0));
}

#[test]
fn a_locus_through_graph_points_searches_every_sample() {
    // `Ekstremalpunkt` deler søk gjennom en omregning; i kladden må hver verdi søke selv.
    let mut c = Construction::new();
    let ids = inputs(&mut c, &["a = 1", "f(x) = (x - a)^2 + a"]);
    let extremum = input(&mut c, "E = Ekstremalpunkt(f, 1, -20, 20)");
    let s = input(&mut c, "s = GeometriskSted(E, a)");
    let found = points(&c, s);
    assert!(found.iter().all(|p| (p.x - p.y).abs() < 1e-5), "{found:?}");
    let spread = found.iter().map(|p| p.x).fold(0.0f64, |m, x| m.max(x.abs()));
    assert!(spread > 4.9, "{spread}");
    // Selve konstruksjonen står der den sto.
    c.set_number(ids[0], 2.0).unwrap();
    let at = c.value(extremum).unwrap().as_point().unwrap();
    assert!((at.x - 2.0).abs() < 1e-6, "{at:?}");
}

#[test]
fn undefined_stretches_break_the_curve() {
    let mut c = Construction::new();
    let ids = inputs(&mut c, &["a = 1", "P = (a, sqrt(a^2 - 4))", "s = GeometriskSted(P, a)"]);
    assert_eq!(lines(&c, ids[2]).len(), 2);
    let ids = inputs(&mut c, &["b = 1", "Q = (b, 1/b)", "t = GeometriskSted(Q, b)"]);
    assert_eq!(lines(&c, ids[2]).len(), 2);
}

#[test]
fn a_gesture_samples_coarsely_and_the_release_finishes() {
    let mut c = Construction::new();
    let (a, b, s) = circle_setup(&mut c);
    let fine = points(&c, s).len();
    c.begin_gesture(Some(DeferPolicy::default()));
    c.drag_point(b, 6.0, 0.0).unwrap();
    assert!(c.is_pending(s));
    let coarse = points(&c, s);
    assert!(coarse.len() < fine, "{} mot {fine}", coarse.len());
    assert!(coarse.iter().all(|p| (p.distance(Point2::new(3.0, 0.0)) - 1.0).abs() < 1e-9));
    c.end_group();
    assert!(!c.is_pending(s));
    assert_circle(&points(&c, s), Point2::new(3.0, 0.0), 1.0);
    assert!(points(&c, s).len() >= fine);
    // Å dra driveren venter ingenting: kurven regnes ikke ut på nytt.
    c.begin_gesture(Some(DeferPolicy { budget: Duration::ZERO }));
    c.drag_point(a, 0.0, 2.0).unwrap();
    assert!(!c.is_pending(s));
    c.end_group();
}

#[test]
fn the_locus_is_saved_and_deleted_with_what_it_follows() {
    let mut c = Construction::new();
    let (a, _, s) = circle_setup(&mut c);
    let text = skolecas_expr::to_text(&c.definition_expr(s).unwrap());
    assert_eq!(text, "s = GeometriskSted(M, A)");
    let records = c.export().unwrap();
    let again = Construction::import(&records, Vec::new()).unwrap();
    let loaded = again.find("s").unwrap();
    assert_circle(&points(&again, loaded), Point2::new(2.0, 0.0), 1.0);
    c.rename(a, "Q").unwrap();
    assert_eq!(skolecas_expr::to_text(&c.definition_expr(s).unwrap()), "s = GeometriskSted(M, Q)");
    c.delete(a).unwrap();
    assert!(c.get(s).is_none());
}

#[test]
fn the_arguments_are_checked() {
    let mut c = Construction::new();
    inputs(&mut c, &["A = (0, 0)", "B = (1, 0)", "M = Midtpunkt(A, B)", "N = (2, 2)"]);
    for bad in ["GeometriskSted(M, A)", "GeometriskSted(N, M)", "GeometriskSted(M, N)"] {
        let expr = c.parse(bad).unwrap();
        assert!(c.input(expr).is_err(), "{bad}");
    }
}

#[test]
fn a_slow_chain_still_gives_a_whole_curve() {
    // Hvert punkt koster flere millisekunder. Kurven begrenses av antall utregninger, ikke av
    // klokka, så den blir ikke borte på en treg maskin.
    let mut c = Construction::new();
    input(&mut c, "t = 1");
    let sums = ["p", "q", "r", "u", "w", "m"];
    for (i, name) in sums.iter().enumerate() {
        input(&mut c, &format!("{name} = Sum((t/{})^k/k, k, 1, 10)", i + 5));
    }
    let ids = inputs(&mut c, &["P = (t, p + q + r + u + w + m)", "s = GeometriskSted(P, t)"]);
    let found = points(&c, ids[1]);
    assert!(found.len() > 70, "{} punkter", found.len());
    assert!((found[0].x + 5.0).abs() < 1e-9 && (found[found.len() - 1].x - 5.0).abs() < 1e-9);
}
