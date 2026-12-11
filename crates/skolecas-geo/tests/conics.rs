//! Kjeglesnitt i konstruksjonen: inntasting, kommandoer, skjæringer, tangenter, punkter på kurven,
//! verktøy og lagringsformen.

use skolecas_geo::{
    Conic, ConicDef as C, ConicType, Construction, Definition as D, GeoValue, ObjectId,
    ObjectKind as K, Point2, Tool, ToolSession, Viewport,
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

#[track_caller]
fn conic(c: &Construction, id: ObjectId) -> &Conic {
    match c.value(id) {
        Some(GeoValue::Conic(conic)) => conic,
        other => panic!("ikke et kjeglesnitt: {other:?}"),
    }
}

#[track_caller]
fn point(c: &Construction, id: ObjectId) -> Point2 {
    c.value(id).and_then(skolecas_geo::GeoValue::as_point).expect("punkt")
}

fn text(c: &Construction, id: ObjectId) -> String {
    skolecas_expr::to_text(&c.definition_expr(id).unwrap())
}

fn view() -> Viewport {
    Viewport { xmin: -10.0, xmax: 10.0, ymin: -10.0, ymax: 10.0, px_width: 800.0, px_height: 800.0 }
}

/// Lagre og last, og sjekk at alt kommer likt tilbake.
#[track_caller]
fn roundtrip(c: &Construction) {
    let records = c.export().unwrap();
    let mut copy = Construction::import(&records, Vec::new()).unwrap_or_else(|e| panic!("{e}"));
    // Utsnittet lagres i dokumentets visning, ikke i objektene; økten setter det ved åpning.
    copy.set_search_view(c.search_view());
    for o in c.objects() {
        let other = copy.get(copy.find(&o.name).unwrap()).unwrap();
        assert_eq!(other.definition, o.definition, "{}", o.name);
        assert_eq!(other.kind, o.kind, "{}", o.name);
        assert_eq!(other.value, o.value, "{}", o.name);
    }
    assert_eq!(copy.export().unwrap(), records);
}

#[test]
fn typed_equations_are_conics() {
    let mut c = Construction::new();
    for (text, subtype) in [
        ("x^2/9 + y^2/4 = 1", ConicType::Ellipse),
        ("y^2 = 4x", ConicType::Parabola),
        ("x y = 1", ConicType::Hyperbola),
        ("x^2 + y^2 = 4", ConicType::Circle),
        ("2x^2 + x y + y^2 - 3x + y - 5 = 0", ConicType::Ellipse),
        ("x^2 = y^2", ConicType::Degenerate),
        ("x = y^2 + 1", ConicType::Parabola),
    ] {
        let id = one(&mut c, text);
        assert_eq!(c.get(id).unwrap().kind, K::Conic, "{text}");
        assert_eq!(conic(&c, id).kind(), subtype, "{text}");
        assert!(!c.curves(id, &view()).is_empty(), "{text}");
    }
    roundtrip(&c);
}

#[test]
fn sliders_change_the_subtype() {
    let mut c = Construction::new();
    let ids = input(&mut c, "k x^2 + y^2 = 4");
    let (curve, k) = (ids[0], ids[1]);
    assert_eq!(conic(&c, curve).kind(), ConicType::Circle);
    for (value, subtype) in
        [(0.25, ConicType::Ellipse), (-1.0, ConicType::Hyperbola), (0.0, ConicType::Degenerate)]
    {
        c.set_number(k, value).unwrap();
        assert_eq!(conic(&c, curve).kind(), subtype, "{value}");
    }
    roundtrip(&c);
}

#[test]
fn ellipse_through_a_point_follows_the_foci() {
    let mut c = Construction::new();
    let f1 = one(&mut c, "F = (-3, 0)");
    one(&mut c, "G = (3, 0)");
    let p = one(&mut c, "P = (0, 4)");
    let e = one(&mut c, "k = Ellipse(F, G, P)");
    close(conic(&c, e).eccentricity().unwrap(), 0.6);
    for (x, y) in [(-5.0, 1.0), (1.0, -2.0), (-3.0, 7.0)] {
        c.drag_point(f1, x, y).unwrap();
        assert!(conic(&c, e).distance(point(&c, p)).unwrap() < 1e-8, "({x}, {y})");
    }
    let r = one(&mut c, "r = 5");
    let by_radius = one(&mut c, "Ellipse(F, G, r)");
    let fixed = one(&mut c, "Ellipse(F, G, 7)");
    assert_eq!(c.get(by_radius).unwrap().kind, K::Conic);
    assert_eq!(text(&c, by_radius).split(" = ").nth(1), Some("Ellipse(F, G, r)"));
    // For liten halvakse: udefinert, og tilbake igjen.
    c.set_number(r, 0.5).unwrap();
    assert!(!c.value(by_radius).unwrap().is_defined());
    c.set_number(r, 5.0).unwrap();
    assert!(c.value(by_radius).unwrap().is_defined() && c.value(fixed).unwrap().is_defined());
    roundtrip(&c);
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} ≠ {b}");
}

#[test]
fn every_command_and_its_english_name() {
    let mut c = Construction::new();
    for t in ["F = (-2, 0)", "G = (2, 0)", "P = (3, 1)", "A = (0, -3)", "B = (4, -3)"] {
        one(&mut c, t);
    }
    one(&mut c, "d = Linje(A, B)");
    let h = one(&mut c, "h = Hyperbel(F, G, 1)");
    let h2 = one(&mut c, "Hyperbola(F, G, P)");
    let par = one(&mut c, "p = Parabel(F, d)");
    let par2 = one(&mut c, "Parabola(G, d)");
    for t in ["Q = (0, 2)", "R = (1, -1)"] {
        one(&mut c, t);
    }
    let five = one(&mut c, "k = Kjeglesnitt(F, G, P, Q, R)");
    let five2 = one(&mut c, "Conic(F, G, P, Q, R)");
    assert_eq!(conic(&c, five).q, conic(&c, five2).q);
    for id in [h, h2] {
        assert_eq!(conic(&c, id).kind(), ConicType::Hyperbola);
    }
    for id in [par, par2] {
        assert_eq!(conic(&c, id).kind(), ConicType::Parabola);
    }
    for p in ["F", "G", "P", "Q", "R"] {
        let p = point(&c, c.find(p).unwrap());
        assert!(conic(&c, five).distance(p).unwrap() < 1e-7);
    }
    assert_eq!(input(&mut c, "Brennpunkt(h)").len(), 2);
    assert_eq!(input(&mut c, "Focus(p)").len(), 1);
    assert_eq!(input(&mut c, "Toppunkt(h)").len(), 2);
    assert_eq!(input(&mut c, "Vertex(p)").len(), 1);
    assert_eq!(input(&mut c, "Asymptote(h)").len(), 2);
    assert_eq!(input(&mut c, "Styrelinje(h)").len(), 2);
    assert_eq!(input(&mut c, "Directrix(p)").len(), 1);
    assert_eq!(input(&mut c, "Akse(h)").len(), 2);
    assert_eq!(input(&mut c, "Axes(p)").len(), 1);
    let ecc = one(&mut c, "Eksentrisitet(h)");
    close(c.value(ecc).unwrap().as_number().unwrap(), 2.0);
    let ecc = one(&mut c, "Eccentricity(p)");
    close(c.value(ecc).unwrap().as_number().unwrap(), 1.0);
    let m = one(&mut c, "Sentrum(h)");
    assert!(point(&c, m).distance(Point2::new(0.0, 0.0)) < 1e-9);
    for text in ["Polarlinje(P, h)", "Polar(P, p)"] {
        let id = one(&mut c, text);
        assert_eq!(c.get(id).unwrap().kind, K::Line, "{text}");
    }
    // En ellipse har fire toppunkter og ingen asymptoter.
    let e = one(&mut c, "x^2/9 + y^2/4 = 1");
    let name = c.get(e).unwrap().name.clone();
    assert_eq!(input(&mut c, &format!("Toppunkt({name})")).len(), 4);
    let expr = c.parse(&format!("Asymptote({name})")).unwrap();
    assert!(c.input(expr).is_err());
    // Et toppunkt i en mangekant virker som før.
    one(&mut c, "poly = Mangekant(F, G, P)");
    assert_eq!(input(&mut c, "Vertex(poly, 3)").len(), 1);
    // Egenskapene til en eksplisitt parabel virker også.
    one(&mut c, "y = x^2");
    let graph = c.objects().last().unwrap().name.clone();
    let f = one(&mut c, &format!("Brennpunkt({graph})"));
    assert!(point(&c, f).distance(Point2::new(0.0, 0.25)) < 1e-9);
    roundtrip(&c);
}

#[test]
fn intersections_with_lines_and_conics() {
    let mut c = Construction::new();
    let e = one(&mut c, "x^2/9 + y^2/4 = 1");
    assert_eq!(c.get(e).unwrap().name, "c");
    one(&mut c, "A = (-1, 1)");
    one(&mut c, "B = (1, 1)");
    let line = one(&mut c, "g = Linje(A, B)");
    let found = input(&mut c, "Skjæring(g, c)");
    assert_eq!(found.len(), 2);
    let x = 3.0 * 0.75f64.sqrt();
    close(point(&c, found[0]).x, -x);
    close(point(&c, found[1]).x, x);
    let tall = one(&mut c, "x^2/4 + y^2/9 = 1");
    let tall = c.get(tall).unwrap().name.clone();
    assert_eq!(input(&mut c, &format!("Skjæring(c, {tall})")).len(), 4);
    one(&mut c, "M = (3, 0)");
    one(&mut c, "k = Sirkel(M, 1)");
    assert_eq!(input(&mut c, "Intersect(c, k)").len(), 2);
    // En graf mot en ellipse.
    one(&mut c, "f(x) = x");
    c.set_search_view(Some((-20.0, 20.0)));
    assert_eq!(input(&mut c, "Skjæring(f, c)").len(), 2);
    assert!(c.get(e).is_some() && c.get(line).is_some());
    roundtrip(&c);
}

#[test]
fn tangents_points_on_curves_and_transformations() {
    let mut c = Construction::new();
    let e = one(&mut c, "x^2/9 + y^2/4 = 1");
    one(&mut c, "P = (5, 0)");
    let from_outside = input(&mut c, "Tangent(P, c)");
    assert_eq!(from_outside.len(), 2);
    for id in &from_outside {
        let GeoValue::Line(l) = c.value(*id).unwrap() else { panic!() };
        close((l.a * 5.0 + l.c).abs(), 0.0);
    }
    let on = c.add(D::PointOnObject { object: e, param: 0.7 }).unwrap();
    let name = c.get(on).unwrap().name.clone();
    assert_eq!(input(&mut c, &format!("Tangent({name}, c)")).len(), 1);
    c.drag_point(on, 10.0, 0.0).unwrap();
    assert!(point(&c, on).distance(Point2::new(3.0, 0.0)) < 1e-6, "{:?}", point(&c, on));
    c.drag_point(on, 0.0, -9.0).unwrap();
    assert!(point(&c, on).distance(Point2::new(0.0, -2.0)) < 1e-6);
    one(&mut c, "v = Vektor(P, P)");
    one(&mut c, "Forskyv(c, v)");
    one(&mut c, "O = (0, 0)");
    let turned = one(&mut c, "t = Roter(c, O, 90°)");
    assert!(conic(&c, turned).distance(Point2::new(0.0, 3.0)).unwrap() < 1e-8);
    let area = one(&mut c, "a = Areal(t)");
    close(c.value(area).unwrap().as_number().unwrap(), 6.0 * std::f64::consts::PI);
    assert!(c.hit_test(3.0, 0.0, 0.05).contains(&e));
    assert!(!c.hit_test(0.0, 0.0, 0.05).contains(&e));
    roundtrip(&c);
}

#[test]
fn tools_make_conics() {
    let mut c = Construction::new();
    let click = |c: &mut Construction, s: &mut ToolSession, x: f64, y: f64| {
        s.click_world(c, Point2::new(x, y), 0.05).unwrap()
    };
    let mut s = ToolSession::new(Tool::Ellipse);
    for (x, y) in [(-3.0, 0.0), (3.0, 0.0), (0.0, 4.0)] {
        click(&mut c, &mut s, x, y);
    }
    let e = c.objects().find(|o| matches!(o.definition, D::Conic(C::EllipsePoint { .. }))).unwrap();
    assert_eq!(conic(&c, e.id).kind(), ConicType::Ellipse);
    let mut s = ToolSession::new(Tool::Hyperbola);
    for (x, y) in [(-6.0, 8.0), (6.0, 8.0), (2.0, 9.0)] {
        click(&mut c, &mut s, x, y);
    }
    assert!(c.objects().any(|o| matches!(o.definition, D::Conic(C::HyperbolaPoint { .. }))));
    one(&mut c, "U = (-1, -8)");
    one(&mut c, "V = (1, -8)");
    one(&mut c, "d = Linje(U, V)");
    let mut s = ToolSession::new(Tool::Parabola);
    click(&mut c, &mut s, 20.0, -8.0);
    click(&mut c, &mut s, 1.0, -6.0);
    assert!(c.objects().any(|o| matches!(o.definition, D::Conic(C::Parabola { .. }))));
    let mut s = ToolSession::new(Tool::ConicFivePoints);
    for (x, y) in [(10.0, 0.0), (11.0, 2.0), (13.0, 2.5), (15.0, 0.5), (12.0, -2.0)] {
        click(&mut c, &mut s, x, y);
    }
    let five =
        c.objects().find(|o| matches!(o.definition, D::Conic(C::FivePoints { .. }))).unwrap();
    assert!(five.value.is_defined());
    // Dra hele ellipsen ved brennpunktene og punktet.
    let e =
        c.objects().find(|o| matches!(o.definition, D::Conic(C::EllipsePoint { .. }))).unwrap().id;
    c.drag_object(e, 1.0, 1.0).unwrap();
    assert!(conic(&c, e).center().unwrap().distance(Point2::new(1.0, 1.0)) < 1e-9);
    roundtrip(&c);
}
