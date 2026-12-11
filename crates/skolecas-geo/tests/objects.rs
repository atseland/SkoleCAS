//! Den felles objektmodellen: inntasting, glidere, kurver, grafpunkter og lagringsform.

mod common;

use common::*;
use skolecas_geo::{
    Construction, Definition as D, GeoError, GeoValue, ObjectId, ObjectKind, Suggestion, Tool,
    ToolSession, Viewport,
};

#[track_caller]
fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input_with(expr, skolecas_geo::Sliders::Create).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    input(c, text)[0]
}

fn text(c: &Construction, id: ObjectId) -> String {
    skolecas_expr::to_text(&c.definition_expr(id).unwrap())
}

fn texts(c: &Construction) -> Vec<String> {
    c.objects().map(|o| text(c, o.id)).collect()
}

fn kind(c: &Construction, id: ObjectId) -> ObjectKind {
    c.get(id).unwrap().kind
}

fn view() -> Viewport {
    Viewport { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0, px_width: 800.0, px_height: 800.0 }
}

#[test]
fn free_parameters_become_sliders_in_one_step() {
    let mut c = Construction::new();
    let ids = input(&mut c, "f(x) = a x^2 + b");
    assert_eq!(texts(&c), ["f(x) = a*x^2 + b", "a = 1", "b = 1"]);
    assert_eq!(ids.len(), 3);
    let a = c.find("a").unwrap();
    let spec = c.get(a).unwrap().slider.unwrap();
    assert_eq!((spec.min, spec.max, spec.step), (-5.0, 5.0, 0.1));
    assert!(c.undo());
    assert!(c.is_empty());
    assert!(c.redo());
    assert_eq!(c.len(), 3);
    // Et skrevet tall utenfor intervallet utvider det.
    let k = one(&mut c, "k = 40");
    assert_eq!(c.get(k).unwrap().slider.unwrap().max, 40.0);
    assert_near(number(&c, k), 40.0);
}

#[test]
fn unnamed_input_and_redefinition() {
    let mut c = Construction::new();
    let f = one(&mut c, "x^2");
    let g = one(&mut c, "x + 1");
    let a = one(&mut c, "(1, 2)");
    let sum = one(&mut c, "2 + 3");
    assert_eq!(texts(&c), ["f(x) = x^2", "g(x) = x + 1", "A = (1, 2)", "a = 2 + 3"]);
    assert!(c.get(sum).unwrap().slider.is_none());
    assert_eq!(one(&mut c, "f(x) = x^3"), f);
    assert_eq!(kind(&c, g), ObjectKind::Function);
    assert!(matches!(c.get(a).unwrap().definition, D::FreePoint { .. }));
    for (bad, expected) in [("f(x) = f(x)", GeoError::Cycle), ("q = q + 1", GeoError::Cycle)] {
        let expr = c.parse(bad).unwrap();
        assert_eq!(c.input(expr), Err(expected), "{bad}");
    }
    let expr = c.parse("h(x) = Q(x)").unwrap();
    assert_eq!(c.input(expr), Err(GeoError::UnknownFunction("Q".into())));
    assert_eq!(c.len(), 4);
}

#[test]
fn object_functions_work_through_plain_eval() {
    let mut c = Construction::new();
    let a = one(&mut c, "A = (2, 1)");
    one(&mut c, "B = (5, 5)");
    one(&mut c, "C = (2, 5)");
    one(&mut c, "poly1 = Mangekant(A, B, C)");
    let f = one(&mut c, "f(x) = x(A)*x");
    let area = one(&mut c, "d = Area(poly1) + y(A) + Distance(A, B)");
    let direct = |c: &Construction, s: &str| {
        skolecas_expr::eval_f64(&c.parse(s).unwrap(), &c.env()).unwrap()
    };
    assert_near(direct(&c, "x(A)"), 2.0);
    assert_near(direct(&c, "Distance(A, B)"), 5.0);
    assert_near(direct(&c, "Area(poly1)"), 6.0);
    assert_near(direct(&c, "f(3)"), 6.0);
    assert_near(number(&c, area), 12.0);
    assert_eq!(c.eval_function(f, &[10.0]), Some(20.0));
    c.drag_point(a, 4.0, 1.0).unwrap();
    assert_eq!(c.eval_function(f, &[10.0]), Some(40.0));
    let line = &c.curves(f, &view())[0];
    assert!(line.iter().all(|p| (p.1 - 4.0 * p.0).abs() < 1e-9), "{line:?}");
    // `x(a)` for et tall er fortsatt multiplikasjon.
    one(&mut c, "k = 3");
    assert_eq!(skolecas_expr::to_text(&c.parse("x(k)").unwrap()), "x*k");
}

#[test]
fn equations_lists_text_curves_and_inequalities() {
    let mut c = Construction::new();
    let line = one(&mut c, "y = 2x + 1");
    let vertical = one(&mut c, "x = 2");
    let circle = one(&mut c, "x^2 + y^2 = 4");
    let parabola = one(&mut c, "y = x^2 - 4");
    let list = one(&mut c, "L = {(1, 1), (2, 4)}");
    let note = one(&mut c, "\"hei\"");
    let curve = one(&mut c, "Kurve(2cos(t), 2sin(t), t, 0, 2π)");
    let region = one(&mut c, "x^2 + y^2 < 9");
    assert_eq!(
        [line, vertical, circle, parabola, list, note, curve, region].map(|i| kind(&c, i)),
        [
            ObjectKind::Line,
            ObjectKind::Line,
            ObjectKind::Conic,
            // Eksplisitte grafer forblir grafer.
            ObjectKind::Equation,
            ObjectKind::List,
            ObjectKind::Text,
            ObjectKind::Curve,
            ObjectKind::Inequality,
        ]
    );
    let Some(GeoValue::Line(l)) = c.value(line) else { panic!() };
    assert_near(l.a * 1.0 + l.b * 3.0 + l.c, 0.0);
    let meet = add(&mut c, D::Intersection { a: line, b: vertical, index: 0 });
    assert_point(&c, meet, 2.0, 5.0);
    let view = view();
    for id in [circle, curve, region] {
        let lines = c.curves(id, &view);
        assert!(!lines.is_empty(), "{id:?}");
        let radius = if id == region { 3.0 } else { 2.0 };
        assert!(lines.iter().flatten().all(|p| (p.0.hypot(p.1) - radius).abs() < 1e-3), "{id:?}");
    }
    assert_eq!(c.primitives().iter().filter(|p| p.id == Some(list)).count(), 2);
    assert!(c.hit_test(0.0, 2.0, 0.1).contains(&circle));
    assert!(c.hit_test(3.0, 5.0, 0.1).contains(&parabola));
    assert!(c.hit_test(0.0, -2.0, 0.1).contains(&curve));
}

#[test]
fn large_constants_keep_the_slope() {
    let mut c = Construction::new();
    let line = one(&mut c, "y = 0.1x + 1000000000");
    let Some(GeoValue::Line(l)) = c.value(line) else { panic!() };
    assert!((-l.a / l.b - 0.1).abs() < 1e-15);
}

#[test]
fn deep_function_chains_do_not_hang() {
    let mut c = Construction::new();
    one(&mut c, "a_0(x) = x");
    // Ulike argumenter i de to kallene, så ingen verdi gjenbrukes og kjeden trenger 2^40 kall.
    for i in 1..40 {
        let step = 0.5f64.powi(i);
        one(&mut c, &format!("a_{i}(x) = a_{p}(x) + a_{p}(x + {step})", p = i - 1));
    }
    let last = c.find("a_39").unwrap();
    assert!(c.eval_function(last, &[1.0]).unwrap().is_nan());
}

#[test]
fn suggestions_make_dependent_points() {
    let mut c = Construction::new();
    let f = one(&mut c, "f(x) = x^2 - a");
    let a = c.find("a").unwrap();
    c.set_number(a, 4.0).unwrap();
    let g = one(&mut c, "g(x) = x + 2");
    assert_eq!(
        c.suggestions(f),
        [Suggestion::Roots, Suggestion::Extrema, Suggestion::YIntercept, Suggestion::Intersections]
    );
    let roots = c
        .apply_suggestion(
            f,
            Suggestion::Roots,
            skolecas_geo::WHOLE_LINE.0,
            skolecas_geo::WHOLE_LINE.1,
        )
        .unwrap();
    let low = c
        .apply_suggestion(
            f,
            Suggestion::Extrema,
            skolecas_geo::WHOLE_LINE.0,
            skolecas_geo::WHOLE_LINE.1,
        )
        .unwrap();
    let cut = c
        .apply_suggestion(
            f,
            Suggestion::YIntercept,
            skolecas_geo::WHOLE_LINE.0,
            skolecas_geo::WHOLE_LINE.1,
        )
        .unwrap();
    let meet = c
        .apply_suggestion(
            f,
            Suggestion::Intersections,
            skolecas_geo::WHOLE_LINE.0,
            skolecas_geo::WHOLE_LINE.1,
        )
        .unwrap();
    assert_eq!((roots.len(), low.len(), cut.len(), meet.len()), (2, 1, 1, 2));
    assert_point(&c, roots[0], -2.0, 0.0);
    assert_point(&c, low[0], 0.0, -4.0);
    assert_point(&c, meet[1], 3.0, 5.0);
    // Samme forslag en gang til lager ingenting nytt.
    assert!(
        c.apply_suggestion(
            f,
            Suggestion::Roots,
            skolecas_geo::WHOLE_LINE.0,
            skolecas_geo::WHOLE_LINE.1
        )
        .unwrap()
        .is_empty()
    );
    c.set_number(a, 1.0).unwrap();
    assert_point(&c, roots[1], 1.0, 0.0);
    assert_point(&c, cut[0], 0.0, -1.0);
    c.set_number(a, -1.0).unwrap();
    assert!(undefined(&c, roots[0]));
    c.set_number(a, 4.0).unwrap();
    assert_point(&c, roots[0], -2.0, 0.0);
    assert!(c.suggestions(a).is_empty());
    let _ = g;
}

#[test]
fn graphs_intersect_lines_and_circles() {
    let mut c = Construction::new();
    let f = one(&mut c, "f(x) = x^2");
    let a = free(&mut c, 0.0, 4.0);
    let b = free(&mut c, 1.0, 4.0);
    let segment = add(&mut c, D::Segment { a, b });
    let line = add(&mut c, D::LineThrough { a, b });
    let o = free(&mut c, 0.0, 0.0);
    let through = free(&mut c, 0.0, 2.0);
    let circle = add(&mut c, D::CircleCenterPoint { center: o, through });
    let on = |c: &mut Construction, b, index| {
        add(c, D::GraphIntersection { a: f, b, index, from: -10.0, to: 10.0 })
    };
    let left = on(&mut c, line, 0);
    let only = on(&mut c, segment, 0);
    let ring = on(&mut c, circle, 1);
    assert_point(&c, left, -2.0, 4.0);
    assert!(undefined(&c, only));
    let y = f64::midpoint(-1.0, 17f64.sqrt());
    assert_point(&c, ring, y.sqrt(), y);
    c.drag_point(b, 4.0, 4.0).unwrap();
    assert_point(&c, only, 2.0, 4.0);

    // Verktøyet: ett klikk i krysset.
    let mut tool = ToolSession::new(Tool::Intersect);
    tool.set_view(-10.0, 10.0);
    let before = c.len();
    tool.click_world(&mut c, pt(-2.0, 4.0), 0.2).unwrap();
    assert_eq!(c.len(), before + 1);
}

#[test]
fn transformed_polygons_get_vertices() {
    let mut c = Construction::new();
    for (x, y) in [(1.0, 1.0), (3.0, 1.0), (1.0, 2.0)] {
        free(&mut c, x, y);
    }
    one(&mut c, "poly1 = Mangekant(A, B, C)");
    one(&mut c, "y = 0x");
    let axis = c.objects().last().unwrap().name.clone();
    let image = input(&mut c, &format!("Speil(poly1, {axis})"));
    assert_eq!(image.len(), 4);
    assert_eq!(name(&c, image[0]), "poly1'");
    assert_eq!([name(&c, image[1]), name(&c, image[3])], ["A'", "C'"]);
    assert_point(&c, image[3], 1.0, -2.0);
    c.drag_point(c.find("C").unwrap(), 1.0, 5.0).unwrap();
    assert_point(&c, image[3], 1.0, -5.0);
}

#[test]
fn angle_bisectors_of_two_lines_and_dilation() {
    let mut c = Construction::new();
    one(&mut c, "y = 0x");
    one(&mut c, "x = 0");
    let mut tool = ToolSession::new(Tool::AngleBisector);
    tool.click_world(&mut c, pt(3.0, 0.0), 0.1).unwrap();
    tool.click_world(&mut c, pt(0.0, 3.0), 0.1).unwrap();
    assert_eq!(c.len(), 4);
    for o in c.objects().skip(2) {
        let GeoValue::Line(l) = &o.value else { panic!() };
        assert_near((l.dir.x / l.dir.y).abs(), 1.0);
    }
    let p = free(&mut c, 2.0, 2.0);
    let center = free(&mut c, 1.0, 1.0);
    let mut tool = ToolSession::new(Tool::Dilate);
    tool.set_value(skolecas_expr::parse("3").unwrap());
    tool.click_world(&mut c, pt(2.0, 2.0), 0.01).unwrap();
    tool.click_world(&mut c, pt(1.0, 1.0), 0.01).unwrap();
    let image = c.objects().last().unwrap();
    assert_eq!(image.value.as_point(), Some(pt(4.0, 4.0)));
    let _ = (p, center);
}

#[test]
fn commands_describe_and_parse_back() {
    let mut c = Construction::new();
    one(&mut c, "A = (0, 0)");
    one(&mut c, "B = (4, 0)");
    let m = one(&mut c, "M = Midtpunkt(A, B)");
    assert_eq!(text(&c, m), "M = Midtpunkt(A, B)");
    let k = one(&mut c, "Circle(M, 2)");
    assert_eq!(text(&c, k), "c = Sirkel(M, 2)");
    one(&mut c, "g = Linje(A, B)");
    let both = input(&mut c, "Skjæring(c, g)");
    assert_eq!(both.len(), 2);
    assert_point(&c, both[0], 0.0, 0.0);
    assert_point(&c, both[1], 4.0, 0.0);
    let d = one(&mut c, "d = Avstand(A, B)");
    assert_near(number(&c, d), 4.0);
    let sum = one(&mut c, "s = Avstand(A, B) + 1");
    assert_near(number(&c, sum), 5.0);
    // Redigering til samme tekst endrer ingenting.
    let revision = c.revision();
    let same = c.parse(&text(&c, k)).unwrap();
    c.edit_input(k, same).unwrap();
    assert_eq!(c.revision(), revision);
    let renamed = c.parse("N = Midtpunkt(A, B)").unwrap();
    c.edit_input(m, renamed).unwrap();
    assert_eq!(text(&c, k), "c = Sirkel(N, 2)");
}

#[test]
fn revisions_follow_undo_and_groups() {
    let mut c = Construction::new();
    let start = c.revision();
    let a = free(&mut c, 0.0, 0.0);
    let saved = c.revision();
    assert_ne!(start, saved);
    c.begin_group();
    c.drag_point(a, 1.0, 0.0).unwrap();
    assert_ne!(c.revision(), saved);
    c.drag_point(a, 0.0, 0.0).unwrap();
    c.end_group();
    assert_eq!(c.revision(), saved);
    c.drag_point(a, 2.0, 0.0).unwrap();
    let moved = c.revision();
    c.undo();
    assert_eq!(c.revision(), saved);
    c.redo();
    assert_eq!(c.revision(), moved);
    c.undo();
    c.drag_point(a, 3.0, 0.0).unwrap();
    assert!(c.revision() != saved && c.revision() != moved);
}

#[test]
fn curve_ranges_follow_parameters() {
    let mut c = Construction::new();
    let k = one(&mut c, "k = Kurve(t, r t, t, 0, b)");
    assert_eq!(kind(&c, k), ObjectKind::Curve);
    assert!(c.find("t").is_none());
    let b = c.find("b").unwrap();
    c.set_number(b, 3.0).unwrap();
    assert_eq!(c.value(k), Some(&GeoValue::Curve { from: 0.0, to: 3.0 }));
    c.set_number(b, -1.0).unwrap();
    assert!(undefined(&c, k));
    c.rename(c.find("r").unwrap(), "s").unwrap();
    assert!(text(&c, k).contains("s*t"));
}
