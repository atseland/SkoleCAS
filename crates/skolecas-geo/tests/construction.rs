mod common;

use std::f64::consts::{FRAC_PI_2, PI};

use common::*;
use skolecas_expr::{Expr, parse};
use skolecas_geo::{
    Color, Construction, Definition as D, GeoError, GeoValue, ObjectId, ObjectKind, Shape,
    SliderSpec,
};

/// Trekant ABC med A = (0,0), B = (4,0), C = (1,3).
fn triangle() -> (Construction, [ObjectId; 3]) {
    let mut c = Construction::new();
    let a = free(&mut c, 0.0, 0.0);
    let b = free(&mut c, 4.0, 0.0);
    let p = free(&mut c, 1.0, 3.0);
    (c, [a, b, p])
}

#[test]
fn circumcenter_via_perpendicular_bisectors() {
    let (mut c, [a, b, p]) = triangle();
    let m = add(&mut c, D::PerpendicularBisector { a, b });
    let side = add(&mut c, D::Segment { a: b, b: p });
    let n = add(&mut c, D::SegmentBisector { segment: side });
    let o = add(&mut c, D::Intersection { a: m, b: n, index: 0 });
    let circle = add(&mut c, D::CircleThreePoints { a, b, c: p });
    let center = add(&mut c, D::Center { object: circle });

    let check = |c: &Construction| {
        let o_pos = point(c, o);
        assert!(o_pos.distance(point(c, center)) < 1e-9);
        let r = o_pos.distance(point(c, a));
        assert_near(o_pos.distance(point(c, b)), r);
        assert_near(o_pos.distance(point(c, p)), r);
    };
    assert_point(&c, o, 2.0, 1.0);
    check(&c);
    c.drag_point(p, 3.0, 5.0).unwrap();
    check(&c);

    // Punkter på linje: ingen omsirkel; kommer tilbake etter drag.
    c.drag_point(p, 8.0, 0.0).unwrap();
    for id in [o, circle, center] {
        assert!(undefined(&c, id));
    }
    c.drag_point(p, 1.0, 3.0).unwrap();
    assert_point(&c, o, 2.0, 1.0);
}

#[test]
fn auto_names() {
    let (mut c, [a, b, p]) = triangle();
    assert_eq!([name(&c, a), name(&c, b), name(&c, p)], ["A", "B", "C"]);
    let line = add(&mut c, D::LineThrough { a, b });
    let seg = add(&mut c, D::Segment { a, b });
    let circle = add(&mut c, D::CircleCenterPoint { center: a, through: b });
    let poly = add(&mut c, D::Polygon { points: vec![a, b, p] });
    let angle = add(&mut c, D::Angle { a: b, vertex: a, c: p });
    let dist = add(&mut c, D::Distance { a, b });
    let v = add(&mut c, D::Vector { from: a, to: b });
    let names: Vec<&str> =
        [line, seg, circle, poly, angle, dist, v].iter().map(|i| name(&c, *i)).collect();
    assert_eq!(names, ["f", "a", "c", "poly1", "α", "β", "u"]);
    let image = add(&mut c, D::Reflect { object: p, mirror: line });
    assert_eq!(name(&c, image), "C'");
    assert_eq!(c.find("C'"), Some(image));
    assert_eq!(
        c.add_named("A", D::FreePoint { x: 0.0, y: 0.0 }),
        Err(GeoError::NameInUse("A".into()))
    );
    assert_eq!(
        c.add_named("sin", D::FreePoint { x: 0.0, y: 0.0 }),
        Err(GeoError::InvalidName("sin".into()))
    );
}

#[test]
fn lines_and_intersections_follow_drag() {
    let (mut c, [a, b, p]) = triangle();
    let base = add(&mut c, D::LineThrough { a, b });
    let height = add(&mut c, D::Perpendicular { line: base, point: p });
    let foot = add(&mut c, D::Intersection { a: base, b: height, index: 0 });
    let parallel = add(&mut c, D::Parallel { line: base, point: p });
    let none = add(&mut c, D::Intersection { a: base, b: parallel, index: 0 });
    let on_none = add(&mut c, D::Midpoint { a: none, b: a });
    assert_point(&c, foot, 1.0, 0.0);
    assert!(undefined(&c, none) && undefined(&c, on_none));
    c.drag_point(p, 3.0, 2.0).unwrap();
    assert_point(&c, foot, 3.0, 0.0);
    let Some(GeoValue::Line(l)) = c.value(parallel) else { panic!() };
    assert_near(l.a * 10.0 + l.b * 2.0 + l.c, 0.0);
    // Sammenfallende punkter gir ingen linje.
    c.drag_point(b, 0.0, 0.0).unwrap();
    assert!(undefined(&c, base) && undefined(&c, foot) && undefined(&c, height));
}

#[test]
fn segments_and_rays_limit_intersections() {
    let (mut c, [a, b, p]) = triangle();
    let seg = add(&mut c, D::Segment { a, b });
    let q = free(&mut c, 6.0, 3.0);
    let down = free(&mut c, 6.0, 2.0);
    let ray = add(&mut c, D::Ray { start: q, through: down });
    let hit = add(&mut c, D::Intersection { a: seg, b: ray, index: 0 });
    assert!(undefined(&c, hit));
    c.drag_object(ray, -4.0, 0.0).unwrap();
    assert_point(&c, hit, 2.0, 0.0);
    // Strålen snus bort fra linjestykket.
    c.drag_point(down, 2.0, 4.0).unwrap();
    assert!(undefined(&c, hit));
    let _ = p;
}

#[test]
fn circle_intersections_and_tangents() {
    let mut c = Construction::new();
    let m = free(&mut c, 0.0, 0.0);
    let n = free(&mut c, 8.0, 0.0);
    let r = c
        .add_slider(Some("r"), 5.0, SliderSpec { min: 0.0, max: 10.0, step: 1.0, position: None })
        .unwrap();
    let radius = c.parse("r").unwrap();
    let k1 = add(&mut c, D::CircleCenterRadius { center: m, radius: radius.clone() });
    let k2 = add(&mut c, D::CircleCenterRadius { center: n, radius });
    let upper = add(&mut c, D::Intersection { a: k1, b: k2, index: 0 });
    let lower = add(&mut c, D::Intersection { a: k1, b: k2, index: 1 });
    assert_point(&c, upper, 4.0, 3.0);
    assert_point(&c, lower, 4.0, -3.0);
    c.set_number(r, 3.0).unwrap();
    assert!(undefined(&c, upper) && undefined(&c, lower));
    c.set_number(r, 5.0).unwrap();
    assert_point(&c, upper, 4.0, 3.0);

    let t0 = add(&mut c, D::Tangent { point: n, circle: k1, index: 0 });
    let t1 = add(&mut c, D::Tangent { point: n, circle: k1, index: 1 });
    for t in [t0, t1] {
        let Some(GeoValue::Line(l)) = c.value(t) else { panic!() };
        assert_near(l.c.abs(), 5.0);
        assert_near(l.a * 8.0 + l.c, 0.0);
    }
    c.drag_point(n, 1.0, 0.0).unwrap();
    assert!(undefined(&c, t0) && undefined(&c, t1));
}

#[test]
fn points_on_objects_keep_their_parameter() {
    let (mut c, [a, b, p]) = triangle();
    let seg = add(&mut c, D::Segment { a, b });
    let s = add(&mut c, D::PointOnObject { object: seg, param: 0.25 });
    assert_point(&c, s, 1.0, 0.0);
    c.drag_point(b, 8.0, 0.0).unwrap();
    assert_point(&c, s, 2.0, 0.0);
    c.drag_point(s, 100.0, 7.0).unwrap();
    assert_point(&c, s, 8.0, 0.0);
    c.drag_point(s, 6.0, -2.0).unwrap();
    assert_point(&c, s, 6.0, 0.0);

    let circle = add(&mut c, D::CircleCenterPoint { center: a, through: p });
    let on = add(&mut c, D::PointOnObject { object: circle, param: 0.0 });
    c.drag_point(on, 0.0, 99.0).unwrap();
    assert_point(&c, on, 0.0, 10f64.sqrt());
    c.drag_object(circle, 1.0, 1.0).unwrap();
    assert_point(&c, on, 1.0, 1.0 + 10f64.sqrt());

    let poly = add(&mut c, D::Polygon { points: vec![a, b, p] });
    let edge = add(&mut c, D::PointOnObject { object: poly, param: 0.0 });
    c.drag_point(edge, 4.0, -5.0).unwrap();
    let side = skolecas_geo::geom::segment(point(&c, a), point(&c, b));
    assert_near(side.distance(point(&c, edge)), 0.0);

    assert_eq!(c.drag_point(seg, 0.0, 0.0), Err(GeoError::NotDraggable));
}

#[test]
fn drag_object_moves_free_parents_once() {
    let (mut c, [a, b, p]) = triangle();
    let seg = add(&mut c, D::Segment { a, b });
    let poly = add(&mut c, D::Polygon { points: vec![a, b, p] });
    c.drag_object(seg, 1.0, 2.0).unwrap();
    assert_point(&c, a, 1.0, 2.0);
    assert_point(&c, b, 5.0, 2.0);
    assert_point(&c, p, 1.0, 3.0);
    c.drag_object(poly, -1.0, -2.0).unwrap();
    assert_point(&c, p, 0.0, 1.0);

    // Et avhengig endepunkt holder objektet fast, og ingenting flyttes.
    let m = add(&mut c, D::Midpoint { a, b });
    let median = add(&mut c, D::Segment { a: m, b: p });
    assert_eq!(c.drag_object(median, 1.0, 1.0), Err(GeoError::NotDraggable));
    assert_eq!(c.drag_object(m, 1.0, 1.0), Err(GeoError::NotDraggable));
    assert_point(&c, p, 0.0, 1.0);

    // Parallell linje: både grunnlinjen og punktet flyttes.
    let base = add(&mut c, D::LineThrough { a, b });
    let par = add(&mut c, D::Parallel { line: base, point: p });
    c.drag_object(par, 0.0, 1.0).unwrap();
    assert_point(&c, a, 0.0, 1.0);
    assert_point(&c, p, 0.0, 2.0);
}

#[test]
fn angle_bisector_and_measurements() {
    let mut c = Construction::new();
    let a = free(&mut c, 1.0, 0.0);
    let v = free(&mut c, 0.0, 0.0);
    let b = free(&mut c, 0.0, 1.0);
    let angle = add(&mut c, D::Angle { a, vertex: v, c: b });
    let bisector = add(&mut c, D::AngleBisector { a, vertex: v, c: b });
    let diagonal = add(&mut c, D::LineThrough { a, b });
    let meet = add(&mut c, D::Intersection { a: bisector, b: diagonal, index: 0 });
    let slope = add(&mut c, D::Slope { line: diagonal });
    let from_line = add(&mut c, D::Distance { a: v, b: diagonal });
    let poly = add(&mut c, D::Polygon { points: vec![a, v, b] });
    let area = add(&mut c, D::Area { object: poly });
    assert_near(number(&c, angle), FRAC_PI_2);
    assert_point(&c, meet, 0.5, 0.5);
    assert_near(number(&c, slope), -1.0);
    assert_near(number(&c, from_line), 0.5f64.sqrt());
    assert_near(number(&c, area), 0.5);
    // 180°: halveringslinjen står normalt på beina.
    c.drag_point(b, -1.0, 0.0).unwrap();
    assert_near(number(&c, angle), PI);
    let Some(GeoValue::Line(l)) = c.value(bisector) else { panic!() };
    assert_near(l.dir.x, 0.0);
    // Loddrett linje har ikke stigningstall.
    c.drag_point(b, 1.0, 5.0).unwrap();
    assert!(undefined(&c, slope));
}

#[test]
fn transformations() {
    let (mut c, [a, b, p]) = triangle();
    let axis = add(&mut c, D::LineThrough { a, b });
    let mirrored = add(&mut c, D::Reflect { object: p, mirror: axis });
    assert_point(&c, mirrored, 1.0, -3.0);
    let through = add(&mut c, D::Reflect { object: p, mirror: a });
    assert_point(&c, through, -1.0, -3.0);
    let quarter = parse("90°").unwrap();
    let turned = add(&mut c, D::Rotate { object: b, center: a, angle: quarter });
    assert_point(&c, turned, 0.0, 4.0);
    let v = add(&mut c, D::Vector { from: a, to: b });
    let moved = add(&mut c, D::Translate { object: p, vector: v });
    assert_point(&c, moved, 5.0, 3.0);
    let circle = add(&mut c, D::CircleCenterPoint { center: a, through: b });
    let big = add(&mut c, D::Dilate { object: circle, center: p, factor: Expr::int(-2) });
    let (center, radius) = c.value(big).unwrap().as_circle().unwrap();
    assert!(center.distance(pt(3.0, 9.0)) < 1e-9);
    assert_near(radius, 8.0);
    assert_eq!(c.get(big).unwrap().kind, ObjectKind::Circle);
    let poly = add(&mut c, D::Polygon { points: vec![a, b, p] });
    let image = add(&mut c, D::Reflect { object: poly, mirror: axis });
    assert_eq!(c.get(image).unwrap().kind, ObjectKind::Polygon);
}

#[test]
fn regular_polygon_and_vertices() {
    let mut c = Construction::new();
    let a = free(&mut c, 0.0, 0.0);
    let b = free(&mut c, 2.0, 0.0);
    let square = add(&mut c, D::RegularPolygon { a, b, n: 4 });
    let third = add(&mut c, D::PolygonVertex { polygon: square, index: 2 });
    let fourth = add(&mut c, D::PolygonVertex { polygon: square, index: 3 });
    assert_point(&c, third, 2.0, 2.0);
    assert_point(&c, fourth, 0.0, 2.0);
    c.redefine(square, D::RegularPolygon { a, b, n: 3 }).unwrap();
    assert_point(&c, third, 1.0, 3f64.sqrt());
    assert!(undefined(&c, fourth));
}

#[test]
fn fixed_length_endpoint_rotates_when_dragged() {
    let mut c = Construction::new();
    let a = free(&mut c, 1.0, 1.0);
    let end = add(&mut c, D::PointAtDistance { from: a, length: Expr::int(2), angle: 0.0 });
    assert_point(&c, end, 3.0, 1.0);
    c.drag_point(end, 1.0, 50.0).unwrap();
    assert_point(&c, end, 1.0, 3.0);
    c.drag_point(a, 0.0, 0.0).unwrap();
    assert_point(&c, end, 0.0, 2.0);
    // Hele linjestykket kan forskyves via startpunktet.
    let side = add(&mut c, D::Segment { a, b: end });
    c.drag_object(side, 1.0, 1.0).unwrap();
    assert_point(&c, a, 1.0, 1.0);
    assert_point(&c, end, 1.0, 3.0);
}

#[test]
fn expressions_reference_objects() {
    let (mut c, [a, b, p]) = triangle();
    let r = c.add_slider(Some("r"), 2.0, SliderSpec::default()).unwrap();
    let double = expression(&mut c, "2r + 1");
    let sum = expression(&mut c, "x(C) + y(C) * 10");
    let dist = expression(&mut c, "Distance(A, B)");
    let seg = add(&mut c, D::Segment { a, b });
    let half = expression(&mut c, "a / 2");
    let to_segment = expression(&mut c, "Avstand(C, a) + Lengde(a)");
    let moved = expression(&mut c, "(x(C) + r, y(C))");
    let circle = {
        let radius = c.parse("Distance(A, B) / r").unwrap();
        add(&mut c, D::CircleCenterRadius { center: a, radius })
    };
    assert_near(number(&c, double), 5.0);
    assert_near(number(&c, sum), 31.0);
    assert_near(number(&c, dist), 4.0);
    assert_near(number(&c, half), 2.0);
    assert_near(number(&c, to_segment), 7.0);
    assert_point(&c, moved, 3.0, 3.0);
    assert_near(c.value(circle).unwrap().as_circle().unwrap().1, 2.0);
    assert_eq!(c.get(moved).unwrap().kind, ObjectKind::Point);

    c.drag_point(b, 6.0, 0.0).unwrap();
    c.set_number(r, 3.0).unwrap();
    assert_near(number(&c, double), 7.0);
    assert_near(number(&c, dist), 6.0);
    assert_near(number(&c, half), 3.0);
    assert_point(&c, moved, 4.0, 3.0);
    assert_near(c.value(circle).unwrap().as_circle().unwrap().1, 2.0);

    // Avhengige punkter kan ikke dras.
    assert_eq!(c.drag_point(moved, 0.0, 0.0), Err(GeoError::NotDraggable));
    // Negativ radius og NaN gir udefinert, som forplanter seg.
    let root = expression(&mut c, "sqrt(r - 5)");
    let text = format!("{} + 1", name(&c, root));
    let after = expression(&mut c, &text);
    assert!(undefined(&c, root) && undefined(&c, after));
    c.set_number(r, 5.0).unwrap();
    assert_near(number(&c, after), 1.0);
    let _ = (p, seg);
}

#[test]
fn expression_type_errors() {
    let (mut c, [a, b, _]) = triangle();
    add(&mut c, D::LineThrough { a, b });
    let bad = |c: &mut Construction, text: &str| {
        let e = c.parse(text).unwrap();
        let before = c.len();
        let result = c.add(D::Expression(e));
        assert!(result.is_err(), "{text}: {result:?}");
        assert_eq!(c.len(), before);
    };
    for text in
        ["A + 1", "f * 2", "q + 1", "x(f)", "Distance(A)", "x((1, 2))", "Radius(A)", "A = B"]
    {
        bad(&mut c, text);
    }
}

#[test]
fn user_functions() {
    let mut c = Construction::new();
    let k = c.add_slider(Some("k"), 2.0, SliderSpec::default()).unwrap();
    let f = expression(&mut c, "f(t) = k t^2");
    assert_eq!(c.value(f), Some(&GeoValue::Function));
    assert_eq!(c.get(f).unwrap().kind, ObjectKind::Function);
    let at3 = expression(&mut c, "f(3) + 1");
    let g = expression(&mut c, "g(s, t) = f(s) + t");
    assert_near(number(&c, at3), 19.0);
    assert_eq!(c.eval_function(g, &[1.0, 5.0]), Some(7.0));
    assert_near(c.eval(&c.parse("g(2, 1)").unwrap()).unwrap(), 9.0);
    c.set_number(k, 3.0).unwrap();
    assert_near(number(&c, at3), 28.0);

    // Rekursjon avvises som sykel.
    let recursive = c.parse("f(t) = f(t) + 1").unwrap();
    assert_eq!(c.redefine(f, D::Expression(recursive)), Err(GeoError::Cycle));
    // Omdefinering til annet antall variabler bryter avhengige kall.
    let two = c.parse("f(s, t) = s + t").unwrap();
    assert!(c.redefine(f, D::Expression(two)).is_err());
    assert_near(number(&c, at3), 28.0);

    c.rename(f, "h").unwrap();
    c.rename(k, "m").unwrap();
    let def = c.get(at3).unwrap().definition.expr().unwrap();
    assert_eq!(skolecas_expr::to_text(def), "h(3) + 1");
    c.set_number(k, 1.0).unwrap();
    assert_near(number(&c, at3), 10.0);
    // Navnet ville blitt fanget av funksjonsvariabelen.
    assert_eq!(c.rename(k, "t"), Err(GeoError::NameCaptured("t".into())));
    assert_eq!(c.find("m"), Some(k));
}

#[test]
fn rename_updates_dependents() {
    let (mut c, [a, b, _]) = triangle();
    let d = expression(&mut c, "Distance(A, B) + x(A)");
    let s = add(&mut c, D::Segment { a, b });
    let t = expression(&mut c, "2a");
    c.rename(a, "P").unwrap();
    c.rename(s, "side").unwrap();
    assert_eq!(
        skolecas_expr::to_text(c.get(d).unwrap().definition.expr().unwrap()),
        "Distance(P, B) + x(P)"
    );
    assert_eq!(skolecas_expr::to_text(c.get(t).unwrap().definition.expr().unwrap()), "2*side");
    c.drag_point(a, 1.0, 0.0).unwrap();
    assert_near(number(&c, d), 4.0);
    assert_near(number(&c, t), 6.0);
    assert_eq!(c.rename(a, "B"), Err(GeoError::NameInUse("B".into())));
    assert_eq!(c.rename(a, "x"), Err(GeoError::InvalidName("x".into())));
    // Navnet er ledig igjen.
    let again = free(&mut c, 0.0, 0.0);
    assert_eq!(name(&c, again), "A");
}

#[test]
fn delete_cascades() {
    let (mut c, [a, b, p]) = triangle();
    let line = add(&mut c, D::LineThrough { a, b });
    let height = add(&mut c, D::Perpendicular { line, point: p });
    let foot = add(&mut c, D::Intersection { a: line, b: height, index: 0 });
    let value = expression(&mut c, "x(C) + 1");
    assert_eq!(c.deletion_set(&[line]), [line, height, foot]);
    assert_eq!(c.delete(p).unwrap(), [p, height, foot, value]);
    assert_eq!(c.len(), 3);
    assert!(c.get(height).is_none() && c.find("C").is_none());
    assert_eq!(c.delete(p), Err(GeoError::UnknownObject(p)));
    assert!(c.undo());
    assert_eq!(c.len(), 7);
    assert_point(&c, foot, 1.0, 0.0);
}

#[test]
fn redefine_detects_cycles_and_reorders() {
    let (mut c, [a, b, p]) = triangle();
    let m = add(&mut c, D::Midpoint { a, b });
    let mm = add(&mut c, D::Midpoint { a: m, b: p });
    assert_eq!(c.redefine(a, D::Midpoint { a: mm, b }), Err(GeoError::Cycle));
    assert_eq!(c.redefine(m, D::Midpoint { a: m, b }), Err(GeoError::Cycle));
    let n = expression(&mut c, "1");
    let n2 = {
        let e = c.parse(&format!("{} + 1", name(&c, n).to_owned())).unwrap();
        add(&mut c, D::Expression(e))
    };
    let back = c.parse(&format!("{} * 2", name(&c, n2).to_owned())).unwrap();
    assert_eq!(c.redefine(n, D::Expression(back)), Err(GeoError::Cycle));
    assert_near(number(&c, n2), 2.0);

    // Foreldre opprettet etter barnet: topologisk rekkefølge må brukes.
    let late = free(&mut c, 10.0, 0.0);
    let later = add(&mut c, D::Midpoint { a: late, b });
    c.redefine(a, D::Midpoint { a: later, b }).unwrap();
    assert_point(&c, a, 5.5, 0.0);
    assert_point(&c, m, 4.75, 0.0);
    c.drag_point(late, 18.0, 0.0).unwrap();
    assert_point(&c, a, 7.5, 0.0);
    assert_point(&c, m, 5.75, 0.0);
    let order = c.topological_order();
    let pos = |id| order.iter().position(|o| *o == id).unwrap();
    assert!(pos(later) < pos(a) && pos(a) < pos(m) && pos(m) < pos(mm));

    // En type som avhengige objekter ikke tåler, avvises.
    assert!(matches!(
        c.redefine(m, D::LineThrough { a: b, b: p }),
        Err(GeoError::WrongType { .. })
    ));
    assert_eq!(c.get(m).unwrap().kind, ObjectKind::Point);
}

#[test]
fn undo_redo_and_groups() {
    let mut c = Construction::new();
    assert!(!c.can_undo() && !c.undo());
    let a = free(&mut c, 0.0, 0.0);
    c.begin_group();
    for i in 1..=10 {
        c.drag_point(a, f64::from(i), 0.0).unwrap();
    }
    c.end_group();
    assert_point(&c, a, 10.0, 0.0);
    assert!(c.undo());
    assert_point(&c, a, 0.0, 0.0);
    assert!(c.redo());
    assert_point(&c, a, 10.0, 0.0);
    assert!(c.undo() && c.undo());
    assert!(c.is_empty() && c.can_redo());

    // Ny endring forkaster gjør-om; id-er gjenbrukes ikke.
    let b = free(&mut c, 1.0, 1.0);
    assert_ne!(a, b);
    assert!(!c.can_redo());

    // Feilede og virkningsløse operasjoner lager ingen steg; avbrutte grupper beholder gjør-om.
    free(&mut c, 2.0, 2.0);
    c.undo();
    assert!(c.rename(b, "sin").is_err());
    c.rename(b, "A").unwrap();
    c.begin_group();
    c.drag_point(b, 9.0, 9.0).unwrap();
    c.cancel_group();
    assert_point(&c, b, 1.0, 1.0);
    assert!(c.can_redo());
    assert!(c.redo());
    assert_eq!(c.len(), 2);
}

#[test]
fn sliders() {
    let mut c = Construction::new();
    let spec = SliderSpec { min: 0.0, max: 1.0, step: 0.1, position: None };
    let s = c.add_slider(None, 0.33, spec).unwrap();
    assert_eq!(number(&c, s), 0.3);
    c.set_number(s, 7.0).unwrap();
    assert_eq!(number(&c, s), 1.0);
    c.set_slider(s, Some(SliderSpec { min: -4.0, max: -2.0, step: 0.0, position: None })).unwrap();
    assert_eq!(number(&c, s), -2.0);
    let angle = expression(&mut c, "30°");
    assert_eq!(c.get(angle).unwrap().kind, ObjectKind::Angle);
    c.set_number(angle, PI).unwrap();
    assert_near(number(&c, angle), PI);
    let text = format!("{} + 1", name(&c, s));
    let dependent = expression(&mut c, &text);
    assert_eq!(c.set_number(dependent, 1.0), Err(GeoError::NotFreeNumber));
    assert!(
        c.set_slider(s, Some(SliderSpec { min: 2.0, max: 1.0, step: 0.0, position: None }))
            .is_err()
    );
    assert!(c.add_slider(Some("A b"), 1.0, spec).is_err());
    assert_eq!(c.len(), 3);
}

#[test]
fn styles_hit_test_and_primitives() {
    let (mut c, [a, b, p]) = triangle();
    let poly = add(&mut c, D::Polygon { points: vec![a, b, p] });
    let seg = add(&mut c, D::Segment { a, b });
    let line = add(&mut c, D::LineThrough { a, b });
    // Punkter foran streker foran mangekanter.
    let hits = c.hit_test(0.01, 0.0, 0.1);
    assert_eq!(hits[0], a);
    assert_eq!(hits.last(), Some(&poly));
    assert_eq!(c.hit_test(2.0, 0.05, 0.1), [line, seg, poly]);
    assert_eq!(c.hit_test(1.5, 1.0, 0.05), [poly]);
    assert_eq!(c.hit_test(-3.0, 0.0, 0.05), [line]);
    assert!(c.hit_test(9.0, 9.0, 0.1).is_empty());

    let mut style = c.get(seg).unwrap().style.clone();
    style.color = Color::rgb(1, 2, 3);
    style.layer = 3;
    style.label_visible = true;
    c.set_style(seg, style).unwrap();
    c.set_visible(line, false).unwrap();
    c.set_auxiliary(line, true).unwrap();
    assert!(c.get(line).unwrap().auxiliary);
    assert_eq!(c.hit_test(2.0, 0.05, 0.1), [seg, poly]);

    let prims = c.primitives();
    assert_eq!(prims.first().unwrap().id, Some(poly));
    assert_eq!(prims.last().unwrap().id, Some(seg));
    assert_eq!(prims.len(), 5);
    let top = prims.last().unwrap();
    assert!(matches!(top.shape, Shape::Segment { .. }));
    assert_eq!(top.label.as_ref().unwrap().anchor, pt(2.0, 0.0));
    assert_eq!(top.style.color, Color::rgb(1, 2, 3));
    c.undo();
    c.undo();
    assert!(c.get(line).unwrap().style.visible);
}

#[test]
fn assignments_from_parsed_input() {
    let mut c = Construction::new();
    let parsed = |c: &Construction, text: &str| D::Expression(c.parse(text).unwrap());
    let d = parsed(&c, "r = 2");
    let r = add(&mut c, d);
    assert_eq!((name(&c, r), number(&c, r)), ("r", 2.0));
    let d = parsed(&c, "A = (1, -2)");
    let a = add(&mut c, d);
    assert_eq!(name(&c, a), "A");
    c.drag_point(a, 3.0, 4.0).unwrap();
    assert_point(&c, a, 3.0, 4.0);
    let d = parsed(&c, "B = (x(A) + r, 0)");
    let b = add(&mut c, d);
    assert_point(&c, b, 5.0, 0.0);
    assert_eq!(c.drag_point(b, 0.0, 0.0), Err(GeoError::NotDraggable));
    let d = parsed(&c, "r = 7");
    c.redefine(r, d).unwrap();
    assert_point(&c, b, 10.0, 0.0);
    let d = parsed(&c, "r = 1");
    assert_eq!(c.add(d), Err(GeoError::NameInUse("r".into())));
}
