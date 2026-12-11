//! Verdier som skal stemme med objektets type og dokumentets innstillinger.

mod common;

use skolecas_geo::{Construction, GeoValue, ObjectId, ObjectKind};

fn add(c: &mut Construction, text: &str) -> ObjectId {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
}

fn set(c: &mut Construction, name: &str, value: f64) {
    let id = c.find(name).unwrap();
    c.set_number(id, value).unwrap();
}

#[expect(clippy::float_cmp, reason = "n er et heltall")]
#[test]
fn an_element_with_a_variable_number_never_has_the_wrong_type() {
    for start in [2.0, 1.0] {
        let mut c = Construction::new();
        add(&mut c, "A = (1, 2)");
        add(&mut c, "l = {A, 7}");
        add(&mut c, &format!("n = {start}"));
        // Leddene i lista har ulik type, og nummeret kan endres: objektet er et tall.
        let w = add(&mut c, "w = Element(l, n)");
        assert_eq!(c.get(w).unwrap().kind, ObjectKind::Number);
        for n in [1.0, 2.0, 1.0, 2.0] {
            set(&mut c, "n", n);
            let value = c.value(w).unwrap();
            let expected = if n == 2.0 { GeoValue::Number(7.0) } else { GeoValue::Undefined };
            assert_eq!(*value, expected, "n = {n}");
        }
    }
    // Er alle leddene punkter, følger objektet nummeret.
    let mut c = Construction::new();
    add(&mut c, "l = {(1, 2), (3, 4)}");
    add(&mut c, "n = 1");
    let w = add(&mut c, "w = Element(l, n)");
    set(&mut c, "n", 2.0);
    assert_eq!(c.value(w).and_then(GeoValue::as_point), Some(common::pt(3.0, 4.0)));
}

#[test]
fn every_name_of_the_numeric_command_keeps_a_matrix() {
    for name in ["Numerisk", "Numeric", "Tilnærm"] {
        let mut c = Construction::new();
        add(&mut c, "M = [[1, 2], [3, 4]]");
        let n = add(&mut c, &format!("N = {name}(M)"));
        assert_eq!(c.get(n).unwrap().kind, ObjectKind::Matrix, "{name}");
        assert!(c.value(n).unwrap().is_defined(), "{name}");
    }
}

#[test]
fn a_cancelled_group_follows_the_angle_unit() {
    let mut c = Construction::new();
    let a = add(&mut c, "a = sin(90)");
    let radians = c.value(a).unwrap().as_number().unwrap();
    c.begin_group();
    c.set_degrees(true);
    c.cancel_group();
    assert!(c.degrees());
    assert_eq!(c.value(a).unwrap().as_number(), Some(1.0), "radianverdien var {radians}");
    // Også gjennom en transaksjon som feiler.
    let failed: Result<(), _> = c.transaction(|c| {
        c.set_degrees(false);
        Err(skolecas_geo::GeoError::NotDraggable)
    });
    assert!(failed.is_err());
    assert_eq!(c.value(a).unwrap().as_number(), Some(radians));
}
