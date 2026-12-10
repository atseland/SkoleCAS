//! Nøstede romkommandoer, vektorer fra tre tall og byttet mellom punkt og vektor.

use skolecas_geo::{Construction, Dimension, GeoValue, ObjectId, ObjectKind as K, SpaceValue};

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

#[track_caller]
fn space(c: &Construction, id: ObjectId) -> &SpaceValue {
    match c.value(id) {
        Some(GeoValue::Space(v)) => v,
        other => panic!("ikke i rommet: {other:?}"),
    }
}

fn points() -> Construction {
    let mut c = Construction::new_space();
    for text in
        ["A = (0, 0, 1)", "B = (1, 0, 1)", "C = (0, 1, 1)", "D = (2, 3, 0)", "E = (2, 3, 5)"]
    {
        one(&mut c, text);
    }
    c
}

fn roundtrip(c: &Construction) {
    let records = c.export().unwrap();
    let copy = Construction::import_in(Dimension::Space, &records, Vec::new(), false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(copy.export().unwrap(), records);
    for o in c.objects() {
        assert_eq!(copy.get(copy.find(&o.name).unwrap()).unwrap().value, o.value, "{}", o.name);
    }
}

#[test]
fn commands_take_commands() {
    let mut c = points();
    let hit = one(&mut c, "S = Skjæring(Plan(A, B, C), Linje(D, E))");
    assert_eq!(c.get(hit).unwrap().kind, K::Point3);
    let SpaceValue::Point(p) = space(&c, hit) else { panic!() };
    assert_eq!((p.x, p.y, p.z), (2.0, 3.0, 1.0));
    assert_eq!(
        skolecas_expr::to_text(&c.definition_expr(hit).unwrap()),
        "S = Skjæring(Plan(A, B, C), Linje(D, E))"
    );
    // Punktene inni er foreldrene.
    let d = c.find("D").unwrap();
    c.drag_point3(d, [4.0, 3.0, 0.0]).unwrap();
    let SpaceValue::Point(p) = space(&c, hit) else { panic!() };
    assert!((p.x - 3.6).abs() < 1e-9 && (p.z - 1.0).abs() < 1e-9, "{p:?}");
    for (text, kind) in [
        ("Linje(Midpunkt(A, B), E)", K::Line3),
        ("Midtpunkt(Linjestykke(A, E))", K::Point3),
        ("Plan(A, Normal(D, Plan(A, B, C)))", K::Plane),
        ("Kule(Midtpunkt(A, B), 2)", K::Sphere),
        ("Skjæring(Plan(A, B, C), Kule((0, 0, 0), 2))", K::Circle3),
        ("Prisme(Mangekant(A, B, C), 3)", K::Solid),
        ("Plan(A, Vektor(0, 0, 1))", K::Plane),
        (
            "Skjæring(Plan((0, 0, 0), (1, 0, 0), (0, 1, 0)), Linje((1, 1, 1), Vektor(0, 0, 2)))",
            K::Point3,
        ),
    ] {
        // `Midpunkt` er skrevet feil med vilje i den første raden under.
        let text = text.replace("Midpunkt(", "Midtpunkt(");
        let id = one(&mut c, &text);
        assert_eq!(c.get(id).unwrap().kind, kind, "{text}");
        assert!(c.value(id).unwrap().is_defined(), "{text}");
    }
    // To skjæringspunkter deles som ellers.
    let expr = c.parse("Skjæring(Linje(D, E), Kule(D, 1))").unwrap();
    assert_eq!(c.input(expr).unwrap().len(), 2);
    let expr = c.parse("Skjæring(Plan(A, B), Linje(D, E))").unwrap();
    assert!(c.input(expr).is_err());
    roundtrip(&c);
}

#[test]
fn measurements_take_commands() {
    let mut c = points();
    let d = one(&mut c, "d = Avstand(D, Plan(A, B, C))");
    assert!((c.value(d).unwrap().as_number().unwrap() - 1.0).abs() < 1e-12);
    let v = one(&mut c, "V = Volum(Kube(A, B))");
    assert!((c.value(v).unwrap().as_number().unwrap() - 1.0).abs() < 1e-12);
    let a = one(&mut c, "w = Vinkel(Linje(D, E), Plan(A, B, C))");
    assert_eq!(c.get(a).unwrap().kind, K::Angle);
    assert!((c.value(a).unwrap().as_number().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    c.drag_point3(c.find("D").unwrap(), [2.0, 3.0, -1.0]).unwrap();
    assert!((c.value(d).unwrap().as_number().unwrap() - 2.0).abs() < 1e-12);
    roundtrip(&c);
}

#[test]
fn three_numbers_make_a_vector_and_a_point_can_become_one() {
    let mut c = Construction::new_space();
    let u = one(&mut c, "u = Vektor(1, 2, 3)");
    assert_eq!(c.get(u).unwrap().kind, K::Vector3);
    let SpaceValue::Vector { start, end } = space(&c, u) else { panic!() };
    assert_eq!((start.x, end.x, end.y, end.z), (0.0, 1.0, 2.0, 3.0));
    let en = one(&mut c, "Vector(4, -5, 6)");
    assert_eq!(c.get(en).unwrap().kind, K::Vector3);
    let p = one(&mut c, "P = (1, 2, 3)");
    assert_eq!(c.get(p).unwrap().kind, K::Point3);
    assert_eq!(c.vector_form(p), Some(false));
    c.set_vector_form(p, true).unwrap();
    assert_eq!((c.get(p).unwrap().kind, c.vector_form(p)), (K::Vector3, Some(true)));
    assert_eq!(skolecas_expr::to_text(&c.definition_expr(p).unwrap()), "P = Vektor(1, 2, 3)");
    assert!(c.undo());
    assert_eq!(c.get(p).unwrap().kind, K::Point3);
    c.set_vector_form(u, false).unwrap();
    assert!(c.is_free_point3(u));
    // Noe bygger på punktet: byttet avvises og ingenting endres.
    one(&mut c, "Kule(P, 1)");
    assert!(c.set_vector_form(p, true).is_err());
    assert_eq!(c.get(p).unwrap().kind, K::Point3);
    roundtrip(&c);
}
