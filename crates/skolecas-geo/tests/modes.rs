//! Vinkelenhet, etikettvalg, synlighetsvilkår, tekster og glidere i grafikkfeltet.

use skolecas_geo::{Construction, GeoValue, Labeling, ObjectId, Point2};

fn input(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn number(c: &Construction, id: ObjectId) -> f64 {
    c.value(id).unwrap().as_number().unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// Vinkelen i radianer.
fn angle(c: &Construction, id: ObjectId) -> f64 {
    match c.value(id) {
        Some(GeoValue::Angle(a)) => a.radians,
        other => panic!("{other:?}"),
    }
}

fn calculate(c: &Construction, text: &str) -> f64 {
    c.eval(&c.parse(text).unwrap()).unwrap()
}

#[test]
fn degree_mode_affects_every_angle_consumer() {
    let mut c = Construction::new();
    let sin = input(&mut c, "a = sin(30)");
    let alpha = input(&mut c, "α = 30°");
    let of_alpha = input(&mut c, "b = sin(α)");
    input(&mut c, "A = (0, 0)");
    input(&mut c, "B = (1, 0)");
    input(&mut c, "C = (0, 1)");
    let measured = input(&mut c, "β = Vinkel(B, A, C)");
    let hooked = input(&mut c, "d = sin(Vinkel(B, A, C))");
    let turned = input(&mut c, "D = Roter(B, A, 90°)");
    input(&mut c, "f(x) = sin(x)");
    let radians = (number(&c, sin), number(&c, of_alpha), number(&c, hooked));
    close(radians.0, 30f64.sin());
    close(radians.1, 0.5);
    close(radians.2, 1.0);

    c.set_degrees(true);
    close(number(&c, sin), 0.5);
    close(angle(&c, alpha), 30f64.to_radians());
    close(number(&c, of_alpha), 0.5);
    close(angle(&c, measured), std::f64::consts::FRAC_PI_2);
    close(number(&c, hooked), 1.0);
    let p = c.value(turned).unwrap().as_point().unwrap();
    close(p.x, 0.0);
    close(p.y, 1.0);
    close(calculate(&c, "sin(30°)"), 0.5);
    close(calculate(&c, "asin(0.5)"), 30.0);
    close(calculate(&c, "f(90)"), 1.0);
    close(calculate(&c, "α"), 30.0);

    // Vinkelgliderne holder seg i radianer internt.
    c.set_number(alpha, 60f64.to_radians()).unwrap();
    close(angle(&c, alpha), 60f64.to_radians());
    close(number(&c, of_alpha), 60f64.to_radians().sin());

    // Angring henter innholdet tilbake, ikke den gamle vinkelenheten.
    assert!(c.undo());
    assert!(c.degrees());
    close(number(&c, sin), 0.5);

    c.set_degrees(false);
    close(number(&c, sin), radians.0);
    close(number(&c, of_alpha), radians.1);
}

#[test]
fn degree_mode_is_applied_while_loading() {
    let mut c = Construction::new();
    c.set_degrees(true);
    input(&mut c, "α = 45°");
    input(&mut c, "a = sin(2α)");
    let records = c.export().unwrap();
    let loaded = Construction::import_with(&records, Vec::new(), true).unwrap();
    close(number(&loaded, loaded.find("a").unwrap()), 1.0);
}

#[test]
fn labeling_policy_applies_to_new_objects() {
    let mut c = Construction::new();
    c.set_labeling(Labeling::Off);
    let a = input(&mut c, "A = (1, 2)");
    assert!(!c.get(a).unwrap().style.label_visible);
    c.set_labeling(Labeling::PointsOnly);
    let b = input(&mut c, "B = (2, 2)");
    let alpha = input(&mut c, "α = 30°");
    assert!(c.get(b).unwrap().style.label_visible);
    assert!(!c.get(alpha).unwrap().style.label_visible);
    // Redefinering beholder valget.
    c.edit_input(b, c.parse("B = (3, 3)").unwrap()).unwrap();
    assert!(c.get(b).unwrap().style.label_visible);
}

#[test]
fn conditions_hide_objects_and_follow_renames() {
    let mut c = Construction::new();
    let a = input(&mut c, "a = 1");
    let p = input(&mut c, "P = (1, 1)");
    c.set_condition(p, Some(c.parse("a > 2").unwrap())).unwrap();
    assert!(!c.is_shown(p));
    assert!(c.primitives().is_empty());
    assert!(c.hit_test(1.0, 1.0, 0.2).is_empty());
    c.set_number(a, 3.0).unwrap();
    assert!(c.is_shown(p));
    assert_eq!(c.hit_test(1.0, 1.0, 0.2), vec![p]);

    c.rename(a, "k").unwrap();
    assert!(c.is_shown(p));
    c.set_number(a, 0.0).unwrap();
    assert!(!c.is_shown(p));
    // Slettes tallet vilkåret viser til, blir objektet stående og vises.
    c.delete(a).unwrap();
    assert!(c.is_shown(p));

    assert!(c.set_condition(p, Some(c.parse("ukjent_9 > 1").unwrap())).is_err());
}

#[test]
fn fixed_objects_cannot_be_dragged() {
    let mut c = Construction::new();
    let a = input(&mut c, "A = (0, 0)");
    let b = input(&mut c, "B = (1, 0)");
    let s = input(&mut c, "s = Linjestykke(A, B)");
    let mut style = c.get(a).unwrap().style.clone();
    style.look.fixed = true;
    c.set_style(a, style).unwrap();
    assert!(!c.is_movable(a));
    assert!(!c.is_movable(s));
    assert!(c.drag_point(a, 2.0, 2.0).is_err());
    assert!(c.is_movable(b));
}

#[test]
fn texts_have_a_place_and_can_be_moved() {
    let mut c = Construction::new();
    let t = input(&mut c, "Tekst(\"Hei\", (1, 2))");
    let placed = c.text_placement(t).unwrap();
    assert_eq!((placed.text.as_str(), placed.latex), ("Hei", false));
    assert_eq!(placed.position, Point2::new(1.0, 2.0));
    assert!(c.is_movable(t));
    c.drag_object(t, 0.5, -1.0).unwrap();
    assert_eq!(c.text_placement(t).unwrap().position, Point2::new(1.5, 1.0));

    let p = input(&mut c, "P = (4, 4)");
    let formula = input(&mut c, "LaTeX(\"\\\\frac{1}{2}\", P)");
    let placed = c.text_placement(formula).unwrap();
    assert!(placed.latex);
    assert_eq!(placed.text, r"\frac{1}{2}");
    assert_eq!(placed.position, Point2::new(4.0, 4.0));
    assert!(!c.is_movable(formula));
    c.drag_point(p, 5.0, 5.0).unwrap();
    assert_eq!(c.text_placement(formula).unwrap().position, Point2::new(5.0, 5.0));

    // Tekster overlever lagring.
    let records = c.export().unwrap();
    let loaded = Construction::import(&records, Vec::new()).unwrap();
    assert_eq!(loaded.text_placement(loaded.find("P").unwrap()), None);
    let again = loaded.objects().filter_map(|o| loaded.text_placement(o.id)).count();
    assert_eq!(again, 2);
}

#[test]
fn sliders_can_be_placed_in_the_view() {
    let mut c = Construction::new();
    let a = input(&mut c, "a = 1");
    c.set_slider_position(a, Some(Point2::new(-3.0, 2.0))).unwrap();
    assert_eq!(c.slider_position(a), Some(Point2::new(-3.0, 2.0)));
    c.set_number(a, 2.0).unwrap();
    assert_eq!(c.slider_position(a), Some(Point2::new(-3.0, 2.0)));
    c.set_slider_position(a, None).unwrap();
    assert_eq!(c.slider_position(a), None);
}
