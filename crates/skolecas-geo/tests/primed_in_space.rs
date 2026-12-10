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

fn items(c: &Construction) -> Vec<Item3> {
    let quality = Quality { implicit_cells: 24, ..Quality::default() };
    c.space_items(&ViewBox::cube(5.0), &quality, 400.0)
}

fn meshes(c: &Construction, name: &str) -> usize {
    let id = c.find(name).unwrap().0;
    items(c).iter().filter(|i| matches!(i, Item3::Mesh { object: Some(o), .. } if *o == id)).count()
}

/// Hvert hjørne i flaten ligger på `z = height(x, y)`.
#[track_caller]
fn lies_on(c: &Construction, name: &str, height: impl Fn(f64, f64) -> f64) {
    let id = c.find(name).unwrap().0;
    let mut corners = 0;
    for item in items(c) {
        let Item3::Mesh { mesh, object: Some(o), .. } = item else { continue };
        if o != id {
            continue;
        }
        for [x, y, z] in mesh.positions {
            let expected = height(f64::from(x), f64::from(y));
            // Hjørner der flaten klippes mot boksen, er interpolert.
            assert!((f64::from(z) - expected).abs() < 5e-3, "({x}, {y}, {z}), ventet {expected}");
            corners += 1;
        }
    }
    assert!(corners > 0, "{name} tegnes ikke");
}

#[test]
fn an_equation_in_z_with_a_derivative_is_a_surface() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^3");
    for (text, name) in [("a: z = f'(y) + x", "a"), ("b: z = f''(x) * y", "b")] {
        input(&mut c, text);
        let (kind, value) = of(&c, name);
        assert_eq!(kind, K::Surface, "{text}: {value:?}");
        assert_eq!(value, GeoValue::Space(SpaceValue::Surface), "{text}");
        assert_eq!(meshes(&c, name), 1, "{text}");
        // Ingen implisitt kurve i planet.
        assert!(c.primitives_of(c.find(name).unwrap()).is_empty(), "{text}");
    }
}

#[test]
fn the_surface_follows_the_function() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "a: z = f'(y) / 4 + x / 4");
    lies_on(&c, "a", |x, y| y / 2.0 + x / 4.0);
    let f = c.find("f").unwrap();
    let new = c.parse("f(x) = x^3 / 9").unwrap();
    c.edit_input(f, new).unwrap();
    assert_eq!(of(&c, "a"), (K::Surface, GeoValue::Space(SpaceValue::Surface)));
    lies_on(&c, "a", |x, y| y * y / 12.0 + x / 4.0);
}

#[test]
fn a_point_in_space_may_use_a_derivative() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "P = (1, 2, f'(3))");
    let (kind, value) = of(&c, "P");
    assert_eq!(kind, K::Point3, "{value:?}");
    assert!(matches!(value, GeoValue::Space(SpaceValue::Point(p)) if (p.z - 6.0).abs() < 1e-9));
}

#[test]
fn a_function_of_two_variables_with_a_derivative_is_drawn() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "h(x, y) = f'(x) * y");
    assert_eq!(of(&c, "h").0, K::Function, "{:?}", of(&c, "h"));
    assert_eq!(meshes(&c, "h"), 1);
}

/// Uten navn blir det heller ikke en funksjon eller en glider av koordinatene.
#[test]
fn unnamed_input_keeps_the_shape() {
    for (text, expected) in [("z = f'(y) + x", K::Surface), ("(1, 2, f'(3))", K::Point3)] {
        let mut c = Construction::new_space();
        input(&mut c, "f(x) = x^2");
        assert_eq!(input(&mut c, text), 2, "{text}");
        assert_eq!(c.objects().last().unwrap().kind, expected, "{text}");
    }
}

#[test]
fn an_equation_without_z_is_read_in_the_room_it_is_written_in() {
    // I 3D er den en flate (en sylinder langs z); i 2D er den en kurve i planet.
    let mut space = Construction::new_space();
    input(&mut space, "f(x) = x^3");
    input(&mut space, "a: y = f'(x) + 1");
    assert_eq!(of(&space, "a").0, K::Surface, "{:?}", of(&space, "a"));
    assert_eq!(meshes(&space, "a"), 1);
    let mut plane = Construction::new();
    input(&mut plane, "f(x) = x^3");
    input(&mut plane, "a: y = f'(x) + 1");
    assert!(!matches!(of(&plane, "a").0, K::Surface | K::Plane), "{:?}", of(&plane, "a"));
}

#[test]
fn a_plane_with_a_derivative_in_a_coefficient_is_a_plane() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "p: x + f'(1) * z = 4");
    let (kind, value) = of(&c, "p");
    assert!(matches!(value, GeoValue::Space(_)), "{kind:?}: {value:?}");
    assert_eq!(meshes(&c, "p"), 1, "{kind:?}: {value:?}");
}

/// I gradmodus er den deriverte av `sin(x)` lik `cos(x)·π/180`, og flaten skal ligge der.
#[test]
fn the_derivative_in_degrees_is_drawn_at_the_right_height() {
    let mut c = Construction::new_space();
    c.set_degrees(true);
    input(&mut c, "f(x) = sin(x)");
    input(&mut c, "a: z = f'(y) + x");
    lies_on(&c, "a", |x, y| x + y.to_radians().cos() * std::f64::consts::PI / 180.0);
}

#[test]
fn parameter_forms_with_a_derivative_are_drawn() {
    let mut c = Construction::new_space();
    input(&mut c, "f(x) = x^2");
    input(&mut c, "r(t) = (t, f'(t), 1)");
    input(&mut c, "s(u, v) = (u, v, f'(u) * v / 4)");
    assert_eq!(of(&c, "r"), (K::Curve3, GeoValue::Space(SpaceValue::Curve)));
    assert_eq!(of(&c, "s"), (K::Surface, GeoValue::Space(SpaceValue::Surface)));
    let id = c.find("r").unwrap().0;
    let lines: Vec<[f32; 3]> = items(&c)
        .into_iter()
        .filter_map(|i| match i {
            Item3::Polyline { points, object: Some(o), .. } if o == id => Some(points),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(!lines.is_empty());
    for [x, y, z] in lines {
        assert!((y - 2.0 * x).abs() < 1e-3 && (z - 1.0).abs() < 1e-3, "({x}, {y}, {z})");
    }
    lies_on(&c, "s", |x, y| x * y / 2.0);
}
