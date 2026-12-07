// Lister, regresjon fra lister og vektorregning i planet.
use skolecas_expr::to_text;
use skolecas_geo::{Construction, GeoValue, ObjectId, ObjectKind as K, Point2};

#[track_caller]
fn one(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn all(c: &mut Construction, texts: &[&str]) {
    for text in texts {
        one(c, text);
    }
}

#[track_caller]
fn refused(c: &mut Construction, text: &str) -> String {
    let before = c.len();
    let error = match c.parse(text) {
        Ok(expr) => c.input(expr).expect_err(text).to_string(),
        Err(e) => e.message.to_string(),
    };
    assert_eq!(c.len(), before, "{text} skal ikke legge igjen noe");
    error
}

#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn kind(c: &Construction, id: ObjectId) -> K {
    c.get(id).unwrap().kind
}

#[track_caller]
fn number(c: &Construction, id: ObjectId) -> f64 {
    let v = c.value(id).unwrap();
    v.as_number().unwrap_or_else(|| panic!("ikke et tall: {v:?}"))
}

#[track_caller]
fn value(c: &mut Construction, text: &str) -> f64 {
    let id = one(c, text);
    number(c, id)
}

/// Listen som tekst: tall og punkter `(x,y)`.
#[track_caller]
fn list(c: &Construction, id: ObjectId) -> String {
    fn show(v: &GeoValue) -> String {
        let n = |x: f64| format!("{}", (x * 1e6).round() / 1e6);
        match v {
            GeoValue::Number(v) => n(*v),
            GeoValue::Point(p) => format!("({},{})", n(p.x), n(p.y)),
            GeoValue::Line(_) => "linje".into(),
            GeoValue::Circle { .. } => "sirkel".into(),
            other => format!("{other:?}"),
        }
    }
    match c.value(id).unwrap() {
        GeoValue::List(items) => items.iter().map(show).collect::<Vec<_>>().join(" "),
        other => panic!("ikke en liste: {other:?}"),
    }
}

#[track_caller]
fn listed(c: &mut Construction, text: &str) -> String {
    let id = one(c, text);
    assert_eq!(kind(c, id), K::List, "{text}");
    list(c, id)
}

#[track_caller]
fn pair(c: &Construction, id: ObjectId) -> (f64, f64) {
    match c.value(id).unwrap() {
        GeoValue::Point(p) => (p.x, p.y),
        GeoValue::Vector { start, end } => (end.x - start.x, end.y - start.y),
        other => panic!("ikke et tallpar: {other:?}"),
    }
}

#[track_caller]
fn assert_pair(c: &mut Construction, text: &str, k: K, x: f64, y: f64) -> ObjectId {
    let id = one(c, text);
    assert_eq!(kind(c, id), k, "{text}");
    let (a, b) = pair(c, id);
    near(a, x);
    near(b, y);
    id
}

fn shown(c: &Construction, id: ObjectId) -> String {
    to_text(&c.definition_expr(id).unwrap())
}

fn roundtrip(c: &Construction) -> Construction {
    let records = c.export().unwrap();
    let copy = Construction::import(&records, Vec::new()).unwrap();
    for object in c.objects() {
        let other = copy.get(copy.find(&object.name).unwrap()).unwrap();
        assert_eq!(other.kind, object.kind, "{}", object.name);
        assert_eq!(other.value, object.value, "{}", object.name);
        assert_eq!(shown(&copy, other.id), shown(c, object.id));
    }
    copy
}

#[test]
fn lists_of_numbers() {
    let mut c = Construction::new();
    all(&mut c, &["l = {3, 1, 2, 3}"]);
    assert_eq!(listed(&mut c, "s = Sorter(l)"), "1 2 3 3");
    assert_eq!(listed(&mut c, "r = Snu(l)"), "3 2 1 3");
    assert_eq!(listed(&mut c, "u = Unik(l)"), "3 1 2");
    assert_eq!(listed(&mut c, "d = Del(s, 2)"), "1 2");
    assert_eq!(listed(&mut c, "d2 = Take(s, 2, 3)"), "2 3");
    assert_eq!(listed(&mut c, "k = Kombiner(d, d2)"), "1 2 2 3");
    assert_eq!(listed(&mut c, "g = Filtrer(l, x > 1)"), "3 2 3");
    assert_eq!(listed(&mut c, "h = Filtrer(l, t < 3, t)"), "1 2");
    near(value(&mut c, "Element(s, 3)"), 3.0);
    near(value(&mut c, "Antall(l)"), 4.0);
    near(value(&mut c, "Sum(l)"), 9.0);
    near(value(&mut c, "Produkt(l)"), 18.0);
    near(value(&mut c, "Min(l)"), 1.0);
    near(value(&mut c, "Maks(l)"), 3.0);
    near(value(&mut c, "max(l) - min(l)"), 2.0);
    near(value(&mut c, "Snitt(l)"), 2.25);
    near(value(&mut c, "Median(l)"), 2.5);
    near(value(&mut c, "StandardavvikP({2, 4, 4, 4, 5, 5, 7, 9})"), 2.0);
    near(value(&mut c, "Stdav({1, 3})"), 2f64.sqrt());
    near(value(&mut c, "2 Snitt(Filtrer(l, x > 1)) + 1"), 19.0 / 3.0);
    near(value(&mut c, "Sum(Sorter(l)) + Antall(Unik(l))"), 12.0);
    near(value(&mut c, "Sum(Følge(k; 1 <= k <= 100))"), 5050.0);
    assert_eq!(listed(&mut c, "q = Sorter(Følge(5 - k; 1 <= k <= 4))"), "1 2 3 4");
    let none = one(&mut c, "Element(l, 9)");
    assert!(!c.value(none).unwrap().is_defined());
    roundtrip(&c);
}

#[test]
fn lists_of_points_and_objects() {
    let mut c = Construction::new();
    all(&mut c, &["A = (3, 1)", "B = (1, 2)", "g = Linje(A, B)", "l = {A, B, (2, 5)}"]);
    let l = c.find("l").unwrap();
    assert_eq!(list(&c, l), "(3,1) (1,2) (2,5)");
    let s = one(&mut c, "s = Sorter(l)");
    assert_eq!(list(&c, s), "(1,2) (2,5) (3,1)");
    let e = assert_pair(&mut c, "P = Element(s, 1)", K::Point, 1.0, 2.0);
    let objects = one(&mut c, "o = {g, A}");
    assert_eq!(list(&c, objects), "linje (3,1)");
    let first = one(&mut c, "h = Element(o, 1)");
    assert_eq!(kind(&c, first), K::Line);
    let f = one(&mut c, "f = Filtrer(l, y > 1.5)");
    assert_eq!(list(&c, f), "(1,2) (2,5)");
    let named = one(&mut c, "f2 = Filtrer(l, y(Q) > 3, Q)");
    assert_eq!(list(&c, named), "(2,5)");
    assert!(c.find("Q").is_none(), "variabelen blir ikke et objekt");
    assert_eq!(listed(&mut c, "p = Punkter({1, 2}, {3, 4})"), "(1,3) (2,4)");
    // Listene følger punktene.
    c.drag_point(c.find("A").unwrap(), 0.0, 9.0).unwrap();
    assert_eq!(list(&c, s), "(0,9) (1,2) (2,5)");
    assert_eq!(pair(&c, e), (0.0, 9.0));
    // Listene tegnes, men et punkt som allerede er et objekt, tegnes ikke en gang til.
    let drawn =
        |c: &Construction, id| c.primitives().into_iter().filter(|p| p.id == Some(id)).count();
    assert_eq!(drawn(&c, s), 1, "bare det skrevne punktet");
    let first = c.hit_test(0.0, 9.0, 0.1)[0];
    assert_eq!(kind(&c, first), K::Point, "punktet går foran listene");
    // `P` står allerede der `A` står, så det er `B` som skjules.
    let b = c.find("B").unwrap();
    let mut hidden = c.get(b).unwrap().style.clone();
    hidden.visible = false;
    c.set_style(b, hidden).unwrap();
    assert_eq!(drawn(&c, l), 2, "et skjult punkt tegnes av listen");
    roundtrip(&c);
}

#[test]
fn numbers_angles_and_segments_stay_numbers_in_lists() {
    let mut c = Construction::new();
    all(&mut c, &["A = (0, 0)", "B = (3, 4)", "s = Linjestykke(A, B)", "a = 2"]);
    assert_eq!(listed(&mut c, "l = {s, a}"), "5 2");
    near(value(&mut c, "Sum(l)"), 7.0);
    let id = one(&mut c, "Element(l, 1)");
    assert_eq!(kind(&c, id), K::Number);
}

#[test]
fn sequences_of_points_are_lists() {
    let mut c = Construction::new();
    let l = one(&mut c, "Følge((k, k^2); 1 <= k <= 4)");
    assert_eq!(list(&c, l), "(1,1) (2,4) (3,9) (4,16)");
    assert_eq!(c.primitives().len(), 4);
    roundtrip(&c);
}

#[test]
fn missing_lists_are_named_and_never_become_sliders() {
    let mut c = Construction::new();
    let message = refused(&mut c, "Sorter(m)");
    assert!(message.contains('m'), "{message}");
    refused(&mut c, "Sum(Følge(k; 1 <= k <= 3)) + Antall(Snu(m))");
    one(&mut c, "l = {1, 2}");
    // Nummeret i listen kan bli en glider.
    let expr = c.parse("Element(l, n)").unwrap();
    assert_eq!(c.input_with(expr, skolecas_geo::Sliders::Create).unwrap().len(), 2);
}

#[test]
fn regression_from_points_follows_them() {
    let mut c = Construction::new();
    all(&mut c, &["A = (0, 1)", "B = (1, 3)", "C = (2, 5)", "D = (3, 7)"]);
    let f = one(&mut c, "f = RegLin({A, B, C, D})");
    assert_eq!(kind(&c, f), K::Function);
    near(c.eval_function(f, &[10.0]).unwrap(), 21.0);
    near(value(&mut c, "R2(f)"), 1.0);
    let r = one(&mut c, "r = Forklaringsgrad(f)");
    c.drag_point(c.find("D").unwrap(), 3.0, 11.0).unwrap();
    near(c.eval_function(f, &[0.0]).unwrap(), 0.2);
    near(c.eval_function(f, &[10.0]).unwrap(), 32.2);
    assert!(number(&c, r) < 0.99);
    near(c.regression_r_squared(f).unwrap(), number(&c, r));
    // Samme tilpasning fra to lister og fra en navngitt liste.
    one(&mut c, "l = {A, B, C, D}");
    let g = one(&mut c, "g = FitLine(l)");
    near(c.eval_function(g, &[10.0]).unwrap(), 32.2);
    let h = one(&mut c, "RegLin({0, 1, 2}; {1, 3, 5})");
    near(c.eval_function(h, &[4.0]).unwrap(), 9.0);
    near(value(&mut c, "R2({(0, 1), (1, 3)}, h)"), 1.0);
    near(value(&mut c, "RSquared(RegLin(l))"), c.regression_r_squared(f).unwrap());
    roundtrip(&c);
}

#[test]
fn r_squared_of_constant_data_is_the_same_everywhere() {
    // Alle y like: 1 når funksjonen treffer dem, ellers udefinert – som i regresjonen selv.
    let mut c = Construction::new();
    all(&mut c, &["l = {(1, 2), (2, 2), (3, 2)}", "f = RegLin(l)", "g(x) = x"]);
    near(value(&mut c, "Forklaringsgrad(f)"), 1.0);
    near(c.regression_r_squared(c.find("f").unwrap()).unwrap(), 1.0);
    let off = c.parse("Forklaringsgrad(l, g)").unwrap();
    assert!(c.input(off).is_err());
}

#[test]
fn every_regression_model() {
    let mut c = Construction::new();
    let check = |c: &mut Construction, text: &str, x: f64, y: f64| {
        let id = one(c, text);
        assert_eq!(kind(c, id), K::Function, "{text}");
        let got = c.eval_function(id, &[x]).unwrap();
        assert!((got - y).abs() < 1e-6, "{text}: {got} != {y}");
    };
    check(&mut c, "RegPoly({(0, 0), (1, 1), (2, 4), (3, 9)}; 2)", 5.0, 25.0);
    check(&mut c, "RegEksp({(0, 2), (1, 6), (2, 18)})", 3.0, 54.0);
    check(&mut c, "RegPot({(1, 3), (2, 12), (3, 27)})", 4.0, 48.0);
    check(&mut c, "RegLog({1, 2, 4}; {1, 1 + ln(2), 1 + ln(4)})", 8.0, 1.0 + 8f64.ln());
    let data: Vec<String> =
        (0..8).map(|x| format!("({x}, {})", 10.0 / (1.0 + 9.0 * (-f64::from(x)).exp()))).collect();
    check(&mut c, &format!("RegLogistisk({{{}}})", data.join(", ")), 20.0, 10.0);
    let message = refused(&mut c, "RegEksp({(0, -1), (1, 2)})");
    assert!(message.contains("positive"), "{message}");
    refused(&mut c, "RegLin({(1, 1)})");
    roundtrip(&c);
}

#[test]
fn vector_arithmetic() {
    let mut c = Construction::new();
    all(&mut c, &["A = (1, 1)", "B = (4, 5)", "u = Vektor(A, B)", "v = Vektor((1, 0))"]);
    assert_pair(&mut c, "w = u + v", K::Vector, 4.0, 4.0);
    assert_pair(&mut c, "d = u - 2v", K::Vector, 1.0, 4.0);
    assert_pair(&mut c, "k = 3u", K::Vector, 9.0, 12.0);
    assert_pair(&mut c, "m = -u/2", K::Vector, -1.5, -2.0);
    assert_pair(&mut c, "Q = A + u", K::Point, 4.0, 5.0);
    assert_pair(&mut c, "r = B - A", K::Vector, 3.0, 4.0);
    assert_pair(&mut c, "M = (A + B)/2", K::Point, 2.5, 3.0);
    assert_pair(&mut c, "p = Projeksjon(u, v)", K::Vector, 3.0, 0.0);
    assert_pair(&mut c, "o = Enhetsvektor(u)", K::Vector, 0.6, 0.8);
    assert_pair(&mut c, "q = Vektor(B)", K::Vector, 4.0, 5.0);
    near(value(&mut c, "s = Skalarprodukt(u, v)"), 3.0);
    near(value(&mut c, "t = u · u"), 25.0);
    near(value(&mut c, "n = |u|"), 5.0);
    near(value(&mut c, "n2 = Lengde(u + v)"), 32f64.sqrt());
    near(value(&mut c, "u v / (|u| |v|)"), 0.6);
    near(value(&mut c, "Skalarprodukt((1, 2), (3, 4))"), 11.0);
    let angle = one(&mut c, "α = Vinkel(u, v)");
    assert_eq!(kind(&c, angle), K::Angle);
    near(number(&c, angle), 0.6f64.acos());
    near(value(&mut c, "ErParallell(u, k)"), 1.0);
    near(value(&mut c, "ErParallell(u, v)"), 0.0);
    near(value(&mut c, "ErVinkelrett(v, Vektor((0, 2)))"), 1.0);
    all(&mut c, &["g = Linje(A, B)", "h = Vinkelrett(g, A)"]);
    near(value(&mut c, "ErVinkelrett(g, h)"), 1.0);
    near(value(&mut c, "ErParallell(g, u)"), 1.0);
    let circle = one(&mut c, "c = Sirkel(A, |u|)");
    near(c.value(circle).and_then(GeoValue::as_circle).unwrap().1, 5.0);
    // Alt følger punktene.
    c.drag_point(c.find("B").unwrap(), 1.0, 3.0).unwrap();
    assert_eq!(pair(&c, c.find("w").unwrap()), (1.0, 2.0));
    near(number(&c, c.find("n").unwrap()), 2.0);
    near(c.value(circle).and_then(GeoValue::as_circle).unwrap().1, 2.0);
    assert_eq!(
        c.value(c.find("w").unwrap()),
        Some(&GeoValue::Vector { start: Point2::new(0.0, 0.0), end: Point2::new(1.0, 2.0) })
    );
    assert!(refused(&mut c, "u + 1").contains("vektor"));
    c.set_degrees(true);
    near(number(&c, angle).to_degrees(), 90.0);
    roundtrip(&c);
}

#[test]
fn renaming_follows_into_lists_and_vectors() {
    let mut c = Construction::new();
    all(&mut c, &["A = (1, 2)", "B = (2, 4)", "l = {A, B}", "f = RegLin(l)", "u = A + B"]);
    c.rename(c.find("A").unwrap(), "P").unwrap();
    assert_eq!(shown(&c, c.find("l").unwrap()), "l = {P, B}");
    assert_eq!(shown(&c, c.find("u").unwrap()), "u = P + B");
    near(c.eval_function(c.find("f").unwrap(), &[3.0]).unwrap(), 6.0);
}
