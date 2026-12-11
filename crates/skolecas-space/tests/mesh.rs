mod common;

use std::f64::consts::PI;

use common::*;
use skolecas_expr::{EmptyEnv, Env};
use skolecas_space::*;

fn surface(src: &str, view: &ViewBox, n: usize) -> Mesh3 {
    function_surface(&expr(src), ["x", "y"], &EmptyEnv, view, Grid::square(n)).unwrap()
}

fn triple(src: &str) -> [skolecas_expr::Expr; 3] {
    let skolecas_expr::Expr::Tuple(items) = expr(src) else { panic!("{src}") };
    items.try_into().unwrap()
}

fn implicit(src: &str, view: &ViewBox, cells: usize) -> Mesh3 {
    implicit_surface(&expr(src), ["x", "y", "z"], &EmptyEnv, view, cells).unwrap()
}

#[test]
fn solid_meshes_are_closed_and_outward() {
    let sphere = Sphere::new(v(1.0, -2.0, 0.5), 3.0).unwrap();
    let mesh = sphere_mesh(&sphere, 96, 48);
    check_valid(&mesh);
    assert_eq!(closed_euler(&mesh, false), 2);
    close(mesh.area(), sphere.area(), 0.005 * sphere.area());
    let moved = sphere_mesh(&Sphere::new(Vec3::ZERO, 3.0).unwrap(), 96, 48);
    close(moved.signed_volume(), sphere.volume(), 0.005 * sphere.volume());
    assert_eq!(orientation_agreement(&mesh), 1.0);
    let smallest = sphere_mesh(&sphere, 3, 2);
    assert_eq!(closed_euler(&smallest, false), 2);

    let cylinder = Cylinder::new(v(0.0, 0.0, -1.0), v(1.0, 2.0, 2.0), 1.5).unwrap();
    let mesh = cylinder_mesh(&cylinder, 128);
    check_valid(&mesh);
    assert_eq!(closed_euler(&mesh, true), 2);
    assert_eq!(orientation_agreement(&mesh), 1.0);
    close(mesh.signed_volume(), cylinder.volume(), 0.002 * cylinder.volume());
    close(mesh.area(), cylinder.surface_area(), 0.002 * cylinder.surface_area());

    let cone = Cone::new(v(2.0, 0.0, 0.0), v(0.0, -3.0, 1.0), 2.0).unwrap();
    let mesh = cone_mesh(&cone, 128);
    check_valid(&mesh);
    assert_eq!(closed_euler(&mesh, true), 2);
    assert_eq!(orientation_agreement(&mesh), 1.0);
    close(mesh.signed_volume(), cone.volume(), 0.002 * cone.volume());
    close(mesh.area(), cone.surface_area(), 0.002 * cone.surface_area());

    for kind in [Regular::Tetrahedron, Regular::Cube, Regular::Dodecahedron, Regular::Icosahedron] {
        let solid = Polyhedron::regular(kind, Vec3::ZERO, 1.5).unwrap();
        let mesh = polyhedron_mesh(&solid);
        check_valid(&mesh);
        assert_eq!(closed_euler(&mesh, true), 2, "{kind:?}");
        assert_eq!(mesh.edges.len() / 2, solid.edges().len());
        assert_eq!(orientation_agreement(&mesh), 1.0);
        close(mesh.signed_volume(), solid.volume(), 1e-5);
        close(mesh.area(), solid.surface_area(), 1e-5);
    }
}

#[test]
fn concave_faces_are_triangulated_correctly() {
    let l = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]]
        .map(|[x, y]| v(x, y, 0.0));
    for shift in 0..l.len() {
        let mut base = l.to_vec();
        base.rotate_left(shift);
        let mesh = polygon_mesh(&Polygon3::new(base.clone()).unwrap());
        check_valid(&mesh);
        close(mesh.area(), 3.0, 1e-6);
        assert_eq!(orientation_agreement(&mesh), 1.0);
        let solid = Polyhedron::right_prism(&base, 1.0).unwrap();
        let mesh = polyhedron_mesh(&solid);
        close(mesh.area(), solid.surface_area(), 1e-5);
        close(mesh.signed_volume(), 3.0, 1e-5);
    }
    // Hjørner på linje.
    let collinear =
        [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]].map(|[x, y]| v(x, y, 0.0));
    close(polygon_mesh(&Polygon3::new(collinear.to_vec()).unwrap()).area(), 4.0, 1e-6);
}

#[test]
fn plane_meshes() {
    let view = ViewBox::cube(1.0);
    let mesh = plane_mesh(&Plane::from_coefficients(0.0, 0.0, 1.0, 0.0).unwrap(), &view);
    check_valid(&mesh);
    close(mesh.area(), 4.0, 1e-6);
    assert_eq!(mesh.edges.len(), 8);
    assert_eq!(orientation_agreement(&mesh), 1.0);
    let tilted = plane_mesh(&Plane::from_coefficients(-1.0, -1.0, -1.0, 0.0).unwrap(), &view);
    assert_eq!(orientation_agreement(&tilted), 1.0);
    assert!(plane_mesh(&Plane::from_coefficients(1.0, 0.0, 0.0, 3.0).unwrap(), &view).is_empty());
}

#[test]
fn function_surface_basics() {
    let view = ViewBox::cube(2.0);
    let mesh = surface("x/2 + y/4", &view, 20);
    check_valid(&mesh);
    assert_eq!(mesh.vertex_count(), 21 * 21);
    assert_eq!(mesh.triangle_count(), 800);
    assert!(!mesh.edges.is_empty());
    close(mesh.area(), 16.0 * (1.0f64 + 0.25 + 0.0625).sqrt(), 1e-4);
    assert_eq!(orientation_agreement(&mesh), 1.0);
    for n in &mesh.normals {
        vclose(Vec3::from_f32(*n), v(-0.5, -0.25, 1.0).normalized().unwrap(), 1e-6);
    }
    // Andreordens differanser er eksakte for andregradsflater, også langs randen.
    let mesh = surface("x^2/8 + y^2/8", &view, 16);
    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
        let expected = v(-f64::from(p[0]) / 4.0, -f64::from(p[1]) / 4.0, 1.0).normalized().unwrap();
        vclose(Vec3::from_f32(*n), expected, 1e-5);
    }
}

#[test]
fn function_surface_is_clipped_to_the_box() {
    let view = ViewBox::cube(5.0);
    let mesh = surface("x^2 + y^2", &view, 100);
    check_valid(&mesh);
    check_inside(&mesh, &view);
    // Randen av den synlige skålen ligger i z = 5, radius √5.
    let top = mesh.positions.iter().filter(|p| (p[2] - 5.0).abs() < 1e-5).count();
    assert!(top > 50);
    // Arealet av paraboloiden under z = 5: π/6·((1 + 4·5)^{3/2} − 1).
    let exact = PI / 6.0 * (21f64.powf(1.5) - 1.0);
    close(mesh.area(), exact, 0.01 * exact);
    assert!(surface("x^2 + y^2 + 10", &view, 30).is_empty());
}

#[test]
fn nan_holes_get_sharp_edges() {
    let view = ViewBox::cube(5.0);
    let mesh = surface("sqrt(9 - x^2 - y^2)", &view, 80);
    check_valid(&mesh);
    check_inside(&mesh, &view);
    // Halvkule med radius 3; randen skal nå helt ned mot sirkelen.
    close(mesh.area(), 18.0 * PI, 0.01 * 18.0 * PI);
    let lowest =
        mesh.positions.iter().filter(|p| f64::from(p[0]).hypot(f64::from(p[1])) > 2.999).count();
    assert!(lowest > 40);
    let mesh = surface("ln(x)", &view, 40);
    check_valid(&mesh);
    assert!(mesh.positions.iter().all(|p| p[0] > 0.0));
}

#[expect(clippy::float_cmp, reason = "floor gir hele tall")]
#[test]
fn poles_and_jumps_make_no_walls() {
    let view = ViewBox::cube(5.0);
    for src in ["1/x", "floor(x)", "1/(x - 0.013)", "tan(x)"] {
        for n in [40, 101, 200] {
            let mesh = surface(src, &view, n);
            check_valid(&mesh);
            check_inside(&mesh, &view);
            assert!(!mesh.is_empty(), "{src}");
            let f = |x: f32| match src {
                "1/x" => 1.0 / x,
                "floor(x)" => x.floor(),
                "tan(x)" => x.tan(),
                _ => 1.0 / (x - 0.013),
            };
            for i in 0..mesh.triangle_count() {
                let [a, b, c] = mesh.triangle(i);
                let [lo, hi] = [a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x)];
                // Ingen trekant går tvers over et sprang eller en pol.
                let (l, h) = (lo as f32 + 1e-4, hi as f32 - 1e-4);
                if l < h {
                    let broken = match src {
                        "1/x" => l < 0.0 && h > 0.0,
                        "floor(x)" => f(l) != f(h),
                        "tan(x)" => f(l) > f(h),
                        _ => l < 0.013 && h > 0.013,
                    };
                    assert!(!broken, "{src} n={n}: trekant fra {lo} til {hi}");
                }
            }
        }
    }
    // Raske svingninger er kontinuerlige og skal ikke få hull.
    let waves = surface("4 sin(5x) sin(5y)", &view, 200);
    assert_eq!(waves.triangle_count(), 80_000);
    // En bratt, men kontinuerlig flate beholdes.
    let steep = surface("40x", &view, 50);
    assert!(!steep.is_empty());
    close(steep.area(), 10.0 * (10.0f64 / 40.0).hypot(10.0), 1e-3);
}

#[test]
fn errors_are_reported() {
    let view = ViewBox::default();
    let result = function_surface(&expr("x + q"), ["x", "y"], &EmptyEnv, &view, Grid::square(4));
    assert!(matches!(result, Err(SpaceError::Eval(_))));
    assert!(implicit_surface(&expr("x = q"), ["x", "y", "z"], &EmptyEnv, &view, 8).is_err());
    let curve = parametric_curve(&triple("(t, q, 0)"), "t", (0.0, 1.0), &EmptyEnv, &view);
    assert!(curve.is_err());
    let bad = parametric_curve(&triple("(t, t, 0)"), "t", (1.0, 1.0), &EmptyEnv, &view);
    assert!(bad.is_err());
    // Udefinert overalt er ikke en feil, bare en tom flate.
    assert!(surface("sqrt(-1 - x^2)", &view, 10).is_empty());
}

#[test]
fn environment_values_and_object_functions() {
    struct Slider;
    impl Env for Slider {
        fn var(&self, name: &str) -> Option<f64> {
            (name == "a").then_some(1.5)
        }
        fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
            (name == "h").then(|| args[0] * 2.0)
        }
    }
    let view = ViewBox::default();
    let mesh =
        function_surface(&expr("a + h(x)*0"), ["x", "y"], &Slider, &view, Grid::square(4)).unwrap();
    assert!(mesh.positions.iter().all(|p| (p[2] - 1.5).abs() < 1e-6));
    // Variabelnavnene styrer aksene.
    let mesh =
        function_surface(&expr("p/10"), ["p", "q"], &EmptyEnv, &view, Grid::square(4)).unwrap();
    assert!(mesh.positions.iter().all(|p| (p[2] - p[0] / 10.0).abs() < 1e-6));
}

#[test]
fn parametric_surfaces() {
    let view = ViewBox::cube(5.0);
    let sphere = triple("(2 cos(u) sin(v), 2 sin(u) sin(v), 2 cos(v))");
    let mesh = parametric_surface(
        &sphere,
        ["u", "v"],
        [(0.0, 2.0 * PI), (0.0, PI)],
        &EmptyEnv,
        &view,
        Grid::square(80),
    )
    .unwrap();
    check_valid(&mesh);
    close(mesh.area(), 16.0 * PI, 0.005 * 16.0 * PI);
    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
        // Normalen er radiell (innover med denne parametriseringen), også i polene.
        let radial = Vec3::from_f32(*p).normalized().unwrap();
        assert!(radial.dot(Vec3::from_f32(*n)) < -0.999, "{p:?} {n:?}");
    }
    assert_eq!(orientation_agreement(&mesh), 1.0);

    // Klipping mot alle sidene.
    let small = ViewBox::cube(1.0);
    let plane = triple("(u, v, 0)");
    let mesh = parametric_surface(
        &plane,
        ["u", "v"],
        [(-5.0, 5.0), (-5.0, 5.0)],
        &EmptyEnv,
        &small,
        Grid::square(33),
    )
    .unwrap();
    check_valid(&mesh);
    check_inside(&mesh, &small);
    close(mesh.area(), 4.0, 1e-5);
}

#[test]
fn curves() {
    let view = ViewBox::cube(5.0);
    let helix = triple("(2 cos(t), 2 sin(t), t/4)");
    let lines = parametric_curve(&helix, "t", (0.0, 4.0 * PI), &EmptyEnv, &view).unwrap();
    assert_eq!(lines.len(), 1);
    let length: f64 = lines[0].windows(2).map(|w| w[0].distance(w[1])).sum();
    let exact = 4.0 * PI * 4.0625f64.sqrt();
    close(length, exact, 0.001 * exact);

    // Klippes og deles ved boksen.
    let wave = triple("(t, 8 sin(t), 0)");
    let lines = parametric_curve(&wave, "t", (-5.0, 5.0), &EmptyEnv, &view).unwrap();
    assert!(lines.len() >= 3, "{}", lines.len());
    assert!(lines.iter().flatten().all(|&p| view.contains(p)));
    assert!(lines.iter().all(|l| l.len() >= 2));

    // Pol: ingen strek fra bunn til topp.
    let pole = triple("(t, 1/t, 0)");
    let lines = parametric_curve(&pole, "t", (-5.0, 5.0), &EmptyEnv, &view).unwrap();
    assert_eq!(lines.len(), 2);

    // Definisjonsområdet nås helt ut.
    let arc = triple("(t, sqrt(1 - t^2), 0)");
    let lines = parametric_curve(&arc, "t", (-3.0, 3.0), &EmptyEnv, &view).unwrap();
    assert_eq!(lines.len(), 1);
    assert!(lines[0][0].x < -0.9999 && lines[0].last().unwrap().x > 0.9999);

    let outside = triple("(t, 100, 0)");
    assert!(parametric_curve(&outside, "t", (-3.0, 3.0), &EmptyEnv, &view).unwrap().is_empty());
}

#[test]
fn implicit_sphere() {
    let view = ViewBox::cube(5.0);
    for cells in [40, 64, 50] {
        let mesh = implicit("x^2 + y^2 + z^2 = 9", &view, cells);
        check_valid(&mesh);
        let exact = 36.0 * PI;
        close(mesh.area(), exact, 0.02 * exact);
        close(mesh.signed_volume(), exact, 0.02 * exact);
        assert_eq!(closed_euler(&mesh, false), 2, "cells = {cells}");
        // Lukket trekantnett: halvannen kant per trekant.
        assert_eq!(mesh.edges.len() / 2, 3 * mesh.triangle_count() / 2);
        for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
            let p = Vec3::from_f32(*p);
            close(p.length(), 3.0, 0.03);
            assert!(p.normalized().unwrap().dot(Vec3::from_f32(*n)) > 0.999);
        }
    }
}

#[test]
fn implicit_torus_and_open_surfaces() {
    let view = ViewBox::cube(4.0);
    let torus = implicit("(sqrt(x^2 + y^2) - 2)^2 + z^2 = 1/2", &view, 48);
    check_valid(&torus);
    assert_eq!(closed_euler(&torus, false), 0);
    let exact = 4.0 * PI * PI * 2.0 * 0.5f64.sqrt();
    close(torus.area(), exact, 0.02 * exact);

    let cylinder = implicit("x^2 + y^2 = 4", &view, 48);
    check_valid(&cylinder);
    check_inside(&cylinder, &view);
    close(cylinder.area(), 32.0 * PI, 0.02 * 32.0 * PI);

    // En pol gir fortegnsskifte uten nullpunkt.
    assert!(implicit("1/(x - 0.013) = 0", &view, 20).is_empty());
    // Udefinerte områder gir hull, ikke NaN.
    let partial = implicit("sqrt(x) + y^2 + z^2 = 3", &view, 32);
    check_valid(&partial);
    assert!(!partial.is_empty());
}

#[test]
fn axes_and_grid() {
    let view = ViewBox::cube(5.0);
    let items = axes(&view, AxisOptions { axes: true, grid: true, frame: true });
    let lines = items.iter().filter(|i| matches!(i, Item3::Polyline { .. })).count();
    // 2·11 rutelinjer, 3 akser med 4 merkestreker hver, 12 kanter.
    assert_eq!(lines, 22 + 3 + 12 + 12);
    let texts: Vec<&str> = items
        .iter()
        .filter_map(|i| match i {
            Item3::Label { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"-4") && texts.contains(&"2") && texts.contains(&"z"));
    assert!(!texts.contains(&"0"));
    // Origo utenfor boksen.
    let off = ViewBox::new(v(10.0, 10.0, 10.0), v(11.0, 12.0, 15.0)).unwrap();
    assert!(!axes(&off, AxisOptions::default()).is_empty());
    assert_eq!(tick_step(10.0, 10.0), 1.0);
    assert_eq!(tick_step(37.0, 10.0), 5.0);
    assert_eq!(tick_step(0.12, 10.0), 0.02);
}
