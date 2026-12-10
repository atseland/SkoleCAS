//! Navngitte likninger og argumenter skrevet rett inn i kommandoer.

use skolecas_geo::{Construction, Definition as D, GeoValue, ObjectId, ObjectKind as K};

mod common;
use common::{assert_near, assert_point, number, point, pt};

#[track_caller]
fn input(c: &mut Construction, text: &str) -> Vec<ObjectId> {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    input(c, text)[0]
}

#[track_caller]
fn fails(c: &mut Construction, text: &str) -> String {
    let before = c.len();
    let revision = c.revision();
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let error = c.input(expr).expect_err(text).to_string();
    assert_eq!((c.len(), c.revision()), (before, revision), "{text}: noe ble endret");
    error
}

fn shown(c: &Construction, id: ObjectId) -> String {
    skolecas_expr::to_text(&c.definition_expr(id).unwrap())
}

fn kind(c: &Construction, id: ObjectId) -> K {
    c.get(id).unwrap().kind
}

fn line_through(c: &Construction, id: ObjectId, x: f64, y: f64) {
    let l = c.value(id).and_then(GeoValue::as_linear).expect("rett kurve");
    let d = l.dir.unit().unwrap();
    let p = pt(x, y) - l.origin;
    assert_near(d.x * p.y - d.y * p.x, 0.0);
}

/// Lagre og last, og sjekk at alt kommer likt tilbake.
#[track_caller]
fn roundtrip(c: &Construction) -> Construction {
    let records = c.export().unwrap();
    let copy = Construction::import(&records, Vec::new()).unwrap_or_else(|e| panic!("{e}"));
    for o in c.objects() {
        let other = copy.get(copy.find(&o.name).unwrap()).unwrap();
        assert_eq!(other.definition, o.definition, "{}", o.name);
        assert_eq!(other.kind, o.kind, "{}", o.name);
        assert_eq!(other.value, o.value, "{}", o.name);
        assert_eq!(shown(&copy, other.id), shown(c, o.id));
    }
    assert_eq!(copy.export().unwrap(), records);
    copy
}

#[test]
fn equations_are_named_with_a_colon() {
    let mut c = Construction::new();
    for (text, expected) in [
        ("k: x^2/16 + y^2/4 = 1", K::Conic),
        ("l: y = x + 1", K::Line),
        ("m: x + 2y = 4", K::Line),
        ("u: x^2 + y^2 < 4", K::Inequality),
        ("kurven: x^3 + y^3 = 3x y", K::Equation),
        ("g1: y = x^2 - 4", K::Equation),
    ] {
        let id = one(&mut c, text);
        let o = c.get(id).unwrap();
        assert_eq!(o.kind, expected, "{text}");
        assert_eq!(o.name, text.split(':').next().unwrap(), "{text}");
        assert!(shown(&c, id).starts_with(&format!("{}: ", o.name)), "{}", shown(&c, id));
    }
    // Uten kolon står likningen for seg, som før.
    let plain = one(&mut c, "x^2 + y^2 = 9");
    assert_eq!(shown(&c, plain), "x^2 + y^2 = 9");
    // Funksjoner, tall og punkter bruker fortsatt likhetstegn.
    let f = one(&mut c, "h: x^2");
    assert_eq!(shown(&c, f), "h(x) = x^2");
    let a = one(&mut c, "a: 3");
    assert_eq!(shown(&c, a), "a = 3");
    roundtrip(&c);
}

/// I 3D-flaten er navngitte likninger plan og flater.
#[test]
fn equations_are_named_with_a_colon_in_space() {
    let mut c = Construction::new_space();
    for (text, expected) in [
        ("E: x + y + z = 1", K::Plane),
        ("W: x + y = 1", K::Plane),
        ("S: z = x^2 + y^2", K::Surface),
        ("T: x^2 + y^2 = 4", K::Surface),
    ] {
        let id = one(&mut c, text);
        let o = c.get(id).unwrap();
        assert_eq!(o.kind, expected, "{text}");
        assert_eq!(o.name, text.split(':').next().unwrap(), "{text}");
    }
}

#[test]
fn named_equations_can_be_used_redefined_and_renamed() {
    let mut c = Construction::new();
    let k = one(&mut c, "k: x^2/16 + y^2/4 = 1");
    let points = input(&mut c, "Skjæring(k, y = x/2 + 1)");
    assert_eq!(points.len(), 2);
    for id in &points {
        let p = point(&c, *id);
        assert_near(p.x * p.x / 16.0 + p.y * p.y / 4.0, 1.0);
        assert_near(p.y, p.x / 2.0 + 1.0);
    }
    // En ny definisjon av samme navn flytter punktene.
    assert_eq!(one(&mut c, "k: x^2 + y^2 = 4"), k);
    for id in &points {
        let p = point(&c, *id);
        assert_near(p.x * p.x + p.y * p.y, 4.0);
    }
    c.rename(k, "m").unwrap();
    assert_eq!(shown(&c, k), "m: x^2 + y^2 = 4");
    assert!(
        shown(&c, points[0]).contains("Skjæring(m, y = x/2 + 1, 1)"),
        "{}",
        shown(&c, points[0])
    );
    // Et navnebytte gir også en likning uten kolon et synlig navn.
    let other = one(&mut c, "y = 2x");
    assert_eq!(shown(&c, other), "y = 2*x");
    c.rename(other, "n").unwrap();
    assert_eq!(shown(&c, other), "n: y = 2*x");
    assert!(c.undo());
    assert_eq!(shown(&c, other), "y = 2*x");
    roundtrip(&c);
}

#[test]
fn line_commands_take_written_points() {
    let mut c = Construction::new();
    let l = one(&mut c, "Linje((0, 2), (1, 2))");
    assert_eq!(kind(&c, l), K::Line);
    line_through(&c, l, 5.0, 2.0);
    let s = one(&mut c, "Linjestykke((0, 0), (3, 4))");
    let id = one(&mut c, "Lengde(Linjestykke((0, 0), (3, 4)))");
    assert_near(number(&c, id), 5.0);
    assert_eq!(kind(&c, s), K::Segment);
    let id = one(&mut c, "Stråle((0, 0), (1, 1))");
    assert_eq!(kind(&c, id), K::Ray);
    let id = one(&mut c, "Vektor((1, 1), (3, 5))");
    assert_eq!(kind(&c, id), K::Vector);
    let m = one(&mut c, "Midtpunkt((1, 1), (3, 5))");
    assert_point(&c, m, 2.0, 3.0);
    let normal = one(&mut c, "Normal(y = x, (2, 0))");
    line_through(&c, normal, 0.0, 2.0);
    let parallel = one(&mut c, "Parallell(y = 2x, (0, 1))");
    line_through(&c, parallel, 1.0, 3.0);
    let bisector = one(&mut c, "Midtnormal((0, 0), (4, 0))");
    line_through(&c, bisector, 2.0, 7.0);
    let id = one(&mut c, "Halveringslinje((1, 0), (0, 0), (0, 1))");
    assert_eq!(kind(&c, id), K::Line);
    let id = one(&mut c, "Stigning(y = 3x - 1)");
    assert_near(number(&c, id), 3.0);
    let id = one(&mut c, "Avstand((0, 0), (3, 4))");
    assert_near(number(&c, id), 5.0);
    // Ingen av de skrevne punktene blir egne objekter, og ingenting av dette kan dras.
    assert!(c.objects().all(|o| o.kind != K::Point || o.id == m));
    for o in c.objects().map(|o| o.id).collect::<Vec<_>>() {
        assert!(!c.is_movable(o), "{}", shown(&c, o));
    }
    assert_eq!(shown(&c, l), format!("{} = Linje((0, 2), (1, 2))", c.get(l).unwrap().name));
    roundtrip(&c);
}

#[test]
fn circle_polygon_and_transform_commands_take_written_arguments() {
    let mut c = Construction::new();
    let circle = one(&mut c, "Sirkel((0, 0), 3)");
    assert_eq!(c.value(circle).and_then(GeoValue::as_circle).unwrap().1, 3.0);
    let through = one(&mut c, "Sirkel((1, 0), (1, 2))");
    assert_eq!(c.value(through).and_then(GeoValue::as_circle).unwrap().1, 2.0);
    let id = one(&mut c, "Sirkel((0, 0), (2, 0), (0, 2))");
    assert_eq!(kind(&c, id), K::Circle);
    let id = one(&mut c, "Sentrum(x^2 + y^2 - 2x = 0)");
    assert_point(&c, id, 1.0, 0.0);
    let area = one(&mut c, "Areal(Mangekant((0, 0), (4, 0), (0, 3)))");
    assert_near(number(&c, area), 6.0);
    let id = one(&mut c, "RegulærMangekant((0, 0), (1, 0), 5)");
    assert_eq!(kind(&c, id), K::Polygon);
    let id = one(&mut c, "Hjørne(Mangekant((0, 0), (4, 0), (0, 3)), 2)");
    assert_point(&c, id, 4.0, 0.0);
    let id = one(&mut c, "Speil((1, 2), y = x)");
    assert_point(&c, id, 2.0, 1.0);
    let id = one(&mut c, "Roter((1, 0), (0, 0), 90°)");
    assert_point(&c, id, 0.0, 1.0);
    let id = one(&mut c, "Forskyv((1, 0), Vektor((0, 0), (2, 3)))");
    assert_point(&c, id, 3.0, 3.0);
    let id = one(&mut c, "Skaler((1, 2), (0, 0), 2)");
    assert_point(&c, id, 2.0, 4.0);
    let id = one(&mut c, "Speil(x^2 + y^2 = 1, x = 2)");
    assert_eq!(kind(&c, id), K::Conic);
    let id = one(&mut c, "Vinkel((1, 0), (0, 0), (0, 1))");
    assert_near(number(&c, id), std::f64::consts::FRAC_PI_2);
    // Et navngitt punkt får merket sitt også med et skrevet speil, og mangekanten får hjørner.
    input(&mut c, "P = (1, 3)");
    let image = one(&mut c, "Speil(P, y = x)");
    assert_eq!(c.get(image).unwrap().name, "P'");
    input(&mut c, "Q = (0, 0)");
    input(&mut c, "R = (2, 0)");
    input(&mut c, "v = Mangekant(P, Q, R)");
    assert_eq!(input(&mut c, "Speil(v, x = 5)").len(), 4);
    roundtrip(&c);
}

#[test]
fn conic_commands_take_written_arguments() {
    let mut c = Construction::new();
    let parabola = one(&mut c, "Parabel((1, 4), y = 2)");
    assert_eq!(kind(&c, parabola), K::Conic);
    let named = format!("Toppunkt({}, 1)", c.get(parabola).unwrap().name);
    let vertex = one(&mut c, &named);
    assert_point(&c, vertex, 1.0, 3.0);
    let id = one(&mut c, "Ellipse((-3, 0), (3, 0), 5)");
    assert_eq!(kind(&c, id), K::Conic);
    let id = one(&mut c, "Ellipse((-3, 0), (3, 0), (0, 4))");
    assert_eq!(kind(&c, id), K::Conic);
    let id = one(&mut c, "Hyperbel((-3, 0), (3, 0), 2)");
    assert_eq!(kind(&c, id), K::Conic);
    let id = one(&mut c, "Kjeglesnitt((3, 0), (-3, 0), (0, 2), (0, -2), (2, 1.5))");
    assert_eq!(kind(&c, id), K::Conic);
    assert_eq!(input(&mut c, "Brennpunkt(x^2/25 + y^2/9 = 1)").len(), 2);
    assert_eq!(input(&mut c, "Asymptote(x^2 - y^2 = 1)").len(), 2);
    let id = one(&mut c, "Eksentrisitet(x^2/25 + y^2/9 = 1)");
    assert_near(number(&c, id), 0.8);
    let id = one(&mut c, "Polarlinje((4, 0), x^2 + y^2 = 4)");
    assert_eq!(kind(&c, id), K::Line);
    assert_eq!(input(&mut c, "Tangent((4, 0), x^2 + y^2 = 4)").len(), 2);
    assert_eq!(input(&mut c, "Tangent((4, 0), Sirkel((0, 0), 2))").len(), 2);
    roundtrip(&c);
}

#[test]
fn intersections_nest_and_follow_their_parents() {
    let mut c = Construction::new();
    let a = one(&mut c, "A = (0, 0)");
    input(&mut c, "B = (4, 0)");
    let centre = one(&mut c, "C = (2, 0)");
    let points = input(&mut c, "Skjæring(Linje(A, B), Sirkel(C, 2))");
    assert_eq!(points.len(), 2);
    assert_point(&c, points[0], 0.0, 0.0);
    assert_point(&c, points[1], 4.0, 0.0);
    let parents = c.get(points[0]).unwrap().parents().to_vec();
    assert_eq!(parents.len(), 3);
    c.drag_point(centre, 1.0, 0.0).unwrap();
    assert_point(&c, points[0], -1.0, 0.0);
    assert_point(&c, points[1], 3.0, 0.0);
    // To linjer har ett punkt, og kan stå inne i en annen kommando uten nummer.
    let m = one(&mut c, "Midtpunkt(Skjæring(x = 2, y = 4), (0, 0))");
    assert_point(&c, m, 1.0, 2.0);
    let deep =
        one(&mut c, "Midtpunkt(Midtpunkt(Midtpunkt(A, B), C), Skjæring(Sirkel(C, 2), y = 0, 2))");
    assert_point(&c, deep, 2.25, 0.0);
    let written = shown(&c, m);
    assert!(written.contains("Skjæring(x = 2, y = 4, 1)"), "{written}");
    let copy = roundtrip(&c);
    assert_eq!(copy.len(), c.len());
    // Å slette en forelder sletter alt som bygger på den.
    c.delete(a).unwrap();
    assert!(c.get(points[0]).is_none() && c.get(deep).is_none() && c.get(m).is_some());
    assert!(c.undo());
    assert!(c.get(deep).is_some());
}

#[test]
fn graphs_take_written_arguments() {
    let mut c = Construction::new();
    let f = one(&mut c, "f(x) = x^2");
    let points = input(&mut c, "Skjæring(f, y = 4)");
    assert_eq!(points.len(), 2);
    assert_point(&c, points[0], -2.0, 4.0);
    assert_point(&c, points[1], 2.0, 4.0);
    assert_eq!(input(&mut c, "Skjæring(x^2 - 2, y = x)").len(), 2);
    assert_eq!(input(&mut c, "Skjæring(f, Linje((0, 1), (1, 2)))").len(), 2);
    c.edit_input(f, c.parse("f(x) = x^2 - 5").unwrap()).unwrap();
    assert_point(&c, points[1], 3.0, 4.0);
    assert!(fails(&mut c, "Skjæring(f, y = -100)").contains("fant ingen punkter"));
    roundtrip(&c);
}

#[test]
fn tangents_to_functions_follow_the_function() {
    let mut c = Construction::new();
    let f = one(&mut c, "f(x) = x^2");
    let t = one(&mut c, "Tangent(2, f)");
    assert_near(c.eval_function(t, &[3.0]).unwrap_or_else(|| line_at(&c, t, 3.0)), 8.0);
    c.edit_input(f, c.parse("f(x) = x^3").unwrap()).unwrap();
    assert_near(c.eval_function(t, &[3.0]).unwrap_or_else(|| line_at(&c, t, 3.0)), 20.0);
    roundtrip(&c);
}

fn line_at(c: &Construction, id: ObjectId, x: f64) -> f64 {
    let l = c.value(id).and_then(GeoValue::as_linear).expect("linje");
    l.origin.y + (x - l.origin.x) * l.dir.y / l.dir.x
}

#[test]
fn points_on_written_curves_can_be_dragged() {
    let mut c = Construction::new();
    let p = one(&mut c, "PunktPå(Sirkel((0, 0), 2), 0)");
    assert_point(&c, p, 2.0, 0.0);
    assert!(c.get(p).unwrap().is_draggable_point());
    c.drag_point(p, 0.0, 10.0).unwrap();
    assert_point(&c, p, 0.0, 2.0);
    assert!(matches!(c.get(p).unwrap().definition, D::Inline(_)));
    assert!(c.undo());
    assert_point(&c, p, 2.0, 0.0);
    roundtrip(&c);
}

#[test]
fn measurements_in_expressions_take_written_arguments() {
    let mut c = Construction::new();
    let a = one(&mut c, "A = (3, 4)");
    let d = one(&mut c, "d = 2*Avstand((0, 0), A)");
    assert_near(number(&c, d), 10.0);
    let n = one(&mut c, "n = Areal(Sirkel(A, 1))/pi + Avstand(Midtpunkt(A, (1, 4)), (2, 2))");
    assert_near(number(&c, n), 3.0);
    // 1 for sirkelen med radius 1, 2 for avstanden fra (2, 4) til (2, 2).
    c.drag_point(a, 6.0, 8.0).unwrap();
    assert_near(number(&c, d), 20.0);
    c.rename(a, "P").unwrap();
    assert!(shown(&c, d).contains("Avstand((0, 0), P)"), "{}", shown(&c, d));
    roundtrip(&c);
}

#[test]
fn editing_and_sliders_keep_written_arguments_working() {
    let mut c = Construction::new();
    let r = one(&mut c, "r = 2");
    let circle = one(&mut c, "c = Sirkel((0, 0), r)");
    let p = one(&mut c, "P = Skjæring(c, y = r - 2, 2)");
    assert_point(&c, p, 2.0, 0.0);
    c.set_number(r, 3.0).unwrap();
    assert!(point(&c, p).distance(pt(8.0f64.sqrt(), 1.0)) < 1e-9);
    c.rename(r, "s").unwrap();
    assert_eq!(shown(&c, p), "P = Skjæring(c, y = s - 2, 2)");
    c.edit_input(circle, c.parse("c = Sirkel((1, 1), s)").unwrap()).unwrap();
    assert_point(&c, p, 4.0, 1.0);
    // Å skrive det viste uttrykket tilbake endrer ingenting.
    let revision = c.revision();
    let text = shown(&c, p);
    c.edit_input(p, c.parse(&text).unwrap()).unwrap();
    assert_eq!(c.revision(), revision);
    // En ring avvises.
    assert!(c.edit_input(circle, c.parse("c = Sirkel(Midtpunkt(P, (0, 0)), 2)").unwrap()).is_err());
    roundtrip(&c);
}

#[test]
fn wrong_arguments_name_what_was_expected() {
    let mut c = Construction::new();
    input(&mut c, "a = 3");
    input(&mut c, "A = (0, 0)");
    input(&mut c, "g: y = x");
    for (text, parts) in [
        (
            "Skjæring(a, g)",
            ["«Skjæring» forventer to objekter som kan skjære hverandre", "«a», som er et tall"],
        ),
        ("Skjæring(3, g)", ["to objekter som kan skjære hverandre", "fikk et tall"]),
        ("Linje(A, y = 2)", ["«Linje» forventer to punkter", "fikk en linje"]),
        ("Midtpunkt(A, 3, 4)", ["«Midtpunkt» forventer", "fikk 3 argumenter"]),
        ("Parabel(y = 1, y = 2)", ["et brennpunkt og en styrelinje", "fikk en linje"]),
        ("Sirkel(g, 2)", ["«Sirkel» forventer", "«g», som er en linje"]),
        ("Linje((0, 0), (b, 1))", ["Ukjent navn", "b"]),
        ("Midtpunkt(Skjæring(g, Sirkel(A, 1)), A)", ["flere løsninger", "Skjæring"]),
        ("Avstand(3, A)", ["«Avstand» forventer", "fikk et tall"]),
    ] {
        let message = fails(&mut c, text);
        for part in parts {
            assert!(message.contains(part), "{text}: {message}");
        }
        assert!(!message.contains('\u{2}'), "{text}: {message}");
    }
}

/// Navn brukeren ikke har skrevet, tas ikke av skrevne argumenter.
#[test]
fn written_arguments_take_no_names() {
    let mut c = Construction::new();
    input(&mut c, "Skjæring(Linje((0, 0), (1, 1)), Sirkel((0, 0), 2))");
    let names: Vec<&str> = c.objects().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn written_arguments_can_read_cells() {
    let mut c = Construction::new();
    let at = "A1".parse().unwrap();
    let set = |c: &mut Construction, text: &str| {
        c.edit_sheet(|sheet, env| {
            sheet.set(at, text, env);
            Ok(())
        })
        .unwrap();
    };
    set(&mut c, "2");
    let m = one(&mut c, "M = Midtpunkt((A1, 0), (0, 0))");
    assert_point(&c, m, 1.0, 0.0);
    set(&mut c, "6");
    assert_point(&c, m, 3.0, 0.0);
}

#[test]
fn the_remaining_command_families_take_written_arguments() {
    let mut c = Construction::new();
    let p = one(&mut c, "PunktIAvstand((1, 1), 2, 0)");
    assert_point(&c, p, 3.0, 1.0);
    let crossing = one(&mut c, "SkjæringYAkse(x^2 - 3)");
    assert_point(&c, crossing, 0.0, -3.0);
    assert_eq!(input(&mut c, "Styrelinje(x^2/25 + y^2/9 = 1)").len(), 2);
    assert_eq!(input(&mut c, "Akse(x^2/25 + y^2/9 = 1)").len(), 2);
    assert_eq!(input(&mut c, "Toppunkt(x^2/25 + y^2/9 = 1)").len(), 4);
    let bisectors = input(&mut c, "Halveringslinje(y = x, y = -x)");
    assert_eq!(bisectors.len(), 2);
    line_through(&c, bisectors[0], 3.0, 0.0);
    line_through(&c, bisectors[1], 0.0, 3.0);
    roundtrip(&c);
}
