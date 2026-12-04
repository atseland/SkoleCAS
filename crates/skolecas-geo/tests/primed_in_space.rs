//! Deriverte funksjoner i uttrykk som hører til rommet: formen avgjør typen, som uten `'`.

use skolecas_geo::{Construction, GeoValue, ObjectKind as K, SpaceValue};
use skolecas_space::{Item3, Quality, ViewBox};

#[track_caller]
fn input(c: &mut Construction, text: &str) -> usize {
    let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"));
    c.objects().count()
}

fn of(c: &Construction, name: &str) -> (K, GeoValue) {
    let object = c.get(c.find(name).unwrap_or_else(|| panic!("mangler {name}"))).unwrap();
    (object.kind, object.value.clone())
}

fn meshes(c: &Construction, name: &str) -> usize {
    let id = c.find(name).unwrap().0;
    let quality = Quality { implicit_cells: 24, ..Quality::default() };
    c.space_items(&ViewBox::cube(5.0), &quality, 400.0)
        .iter()
        .filter(|i| matches!(i, Item3::Mesh { object: Some(o), .. } if *o == id))
        .count()
}

#[test]
fn an_equation_in_z_with_a_derivative_is_a_surface() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^3");
    for (text, name) in [("a: z = f'(y) + x", "a"), ("b: z = f''(x) * y", "b")] {
        input(&mut c, text);
        let (kind, value) = of(&c, name);
        assert_eq!(kind, K::Surface, "{text}: {value:?}");
        assert_eq!(value, GeoValue::Space(SpaceValue::Surface), "{text}");
        assert_eq!(meshes(&c, name), 1, "{text}");
    }
}

#[test]
fn the_surface_follows_the_function() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "a: z = f'(y) + x");
    // z = x + 2y er et plan; som flate har det samme form uansett f.
    assert_eq!(of(&c, "a").0, K::Surface);
    let f = c.find("f").unwrap();
    let new = c.parse("f(x) = x^3").unwrap();
    c.edit_input(f, new).unwrap();
    assert_eq!(of(&c, "a").1, GeoValue::Space(SpaceValue::Surface));
    assert_eq!(meshes(&c, "a"), 1);
}

#[test]
fn a_point_in_space_may_use_a_derivative() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "P = (1, 2, f'(3))");
    let (kind, value) = of(&c, "P");
    assert_eq!(kind, K::Point3, "{value:?}");
    assert!(matches!(value, GeoValue::Space(SpaceValue::Point(p)) if (p.z - 6.0).abs() < 1e-9));
}

#[test]
fn a_function_of_two_variables_with_a_derivative_is_drawn() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "h(x, y) = f'(x) * y");
    assert_eq!(of(&c, "h").0, K::Function, "{:?}", of(&c, "h"));
    assert_eq!(meshes(&c, "h"), 1);
}

/// Uten navn blir det heller ikke en funksjon eller en glider av koordinatene.
#[test]
fn unnamed_input_keeps_the_shape() {
    for (text, expected) in [("z = f'(y) + x", K::Surface), ("(1, 2, f'(3))", K::Point3)] {
        let mut c = Construction::new();
        input(&mut c, "f(x) = x^2");
        assert_eq!(input(&mut c, text), 2, "{text}");
        assert_eq!(c.objects().last().unwrap().kind, expected, "{text}");
    }
}

#[test]
fn an_equation_without_z_stays_in_the_plane() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^3");
    input(&mut c, "a: y = f'(x) + 1");
    assert!(!matches!(of(&c, "a").0, K::Surface | K::Plane), "{:?}", of(&c, "a"));
}

#[test]
fn a_plane_with_a_derivative_in_a_coefficient_is_a_plane() {
    let mut c = Construction::new();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "p: x + f'(1) * z = 4");
    let (kind, value) = of(&c, "p");
    assert!(matches!(value, GeoValue::Space(_)), "{kind:?}: {value:?}");
    assert_eq!(meshes(&c, "p"), 1, "{kind:?}: {value:?}");
}

#[test]
fn degrees_give_the_same_surface_as_without_the_prime() {
    let mut c = Construction::new();
    c.set_degrees(true);
    input(&mut c, "f(x) = sin(x)");
    input(&mut c, "a: z = f'(y) + x");
    assert_eq!(of(&c, "a").1, GeoValue::Space(SpaceValue::Surface));
    assert_eq!(meshes(&c, "a"), 1);
}
