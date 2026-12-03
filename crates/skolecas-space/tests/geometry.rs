mod common;

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use common::{close, v, vclose};
use skolecas_space::*;

fn plane(a: f64, b: f64, c: f64, d: f64) -> Plane {
    Plane::from_coefficients(a, b, c, d).unwrap()
}

fn line(p: Vec3, d: Vec3) -> Line3 {
    Line3::new(p, d).unwrap()
}

#[test]
fn plane_constructors_agree() {
    let (a, b, c) = (v(3.0, 0.0, 0.0), v(0.0, 3.0, 0.0), v(0.0, 0.0, 3.0));
    let p = Plane::through_points(a, b, c).unwrap();
    for q in [a, b, c, v(1.0, 1.0, 1.0)] {
        assert!(p.contains(q));
    }
    let q = Plane::point_normal(a, v(1.0, 1.0, 1.0)).unwrap();
    assert_eq!(plane_plane(&p, &q), PlanePlane::Coincident);
    let r = Plane::point_directions(a, b - a, c - a).unwrap();
    assert_eq!(plane_plane(&p, &r), PlanePlane::Coincident);
}

#[test]
fn degenerate_inputs_are_rejected() {
    let o = Vec3::ZERO;
    assert!(Plane::through_points(o, v(1.0, 1.0, 1.0), v(2.0, 2.0, 2.0)).is_err());
    assert!(Plane::point_normal(o, o).is_err());
    assert!(Plane::point_directions(o, Vec3::X, Vec3::X * -3.0).is_err());
    assert!(Line3::through(o, o).is_err());
    assert!(Line3::new(o, o).is_err());
    assert!(Sphere::new(o, 0.0).is_err());
    assert!(Sphere::new(o, f64::NAN).is_err());
    assert!(Polygon3::new(vec![o, Vec3::X, Vec3::X * 2.0]).is_err());
    assert!(Polygon3::new(vec![o, Vec3::X, v(1.0, 1.0, 0.0), v(0.0, 1.0, 1.0)]).is_err());
    assert!(Cylinder::new(o, o, 1.0).is_err());
    assert!(Cone::new(o, Vec3::Z, -1.0).is_err());
    assert!(ViewBox::new(o, v(1.0, 0.0, 1.0)).is_err());
}

#[test]
fn line_plane_cases() {
    let p = plane(0.0, 0.0, 1.0, 2.0);
    let hit = line_plane(&line(v(1.0, 1.0, 0.0), v(0.0, 0.0, 4.0)), &p);
    let LinePlane::Point { point, t } = hit else { panic!("{hit:?}") };
    vclose(point, v(1.0, 1.0, 2.0), 1e-12);
    close(t, 0.5, 1e-12);
    assert_eq!(line_plane(&line(Vec3::ZERO, Vec3::X), &p), LinePlane::Parallel);
    assert_eq!(line_plane(&line(v(0.0, 0.0, 2.0), Vec3::X), &p), LinePlane::Contained);
    let s = Segment3 { a: Vec3::ZERO, b: Vec3::Z };
    assert_eq!(segment_plane(&s, &p), None);
    let s = Segment3 { a: Vec3::ZERO, b: Vec3::Z * 4.0 };
    vclose(segment_plane(&s, &p).unwrap(), v(0.0, 0.0, 2.0), 1e-12);
}

#[test]
fn plane_plane_cases() {
    let a = plane(1.0, 1.0, 1.0, 6.0);
    let b = plane(1.0, -1.0, 2.0, 5.0);
    let PlanePlane::Line(l) = plane_plane(&a, &b) else { panic!() };
    for t in [-3.0, 0.0, 7.5] {
        assert!(a.contains(l.at(t)) && b.contains(l.at(t)));
    }
    assert_eq!(plane_plane(&a, &plane(2.0, 2.0, 2.0, 1.0)), PlanePlane::Parallel);
    assert_eq!(plane_plane(&a, &plane(-2.0, -2.0, -2.0, -12.0)), PlanePlane::Coincident);
    close(distance_plane_plane(&a, &plane(1.0, 1.0, 1.0, 9.0)), 3f64.sqrt(), 1e-12);
    assert_eq!(distance_plane_plane(&a, &b), 0.0);
}

#[test]
fn line_line_cases() {
    let x = line(Vec3::ZERO, Vec3::X);
    let skew = line(v(2.0, 0.0, 3.0), Vec3::Y);
    let LineLine::Skew { distance, on_a, on_b } = line_line(&x, &skew) else { panic!() };
    close(distance, 3.0, 1e-12);
    vclose(on_a, v(2.0, 0.0, 0.0), 1e-12);
    vclose(on_b, v(2.0, 0.0, 3.0), 1e-12);
    let crossing = line(v(1.0, 1.0, 0.0), v(1.0, 1.0, 0.0));
    let LineLine::Intersect(p) = line_line(&x, &crossing) else { panic!() };
    vclose(p, Vec3::ZERO, 1e-12);
    let parallel = line(v(0.0, 3.0, 4.0), Vec3::X * -2.0);
    let LineLine::Parallel { distance } = line_line(&x, &parallel) else { panic!() };
    close(distance, 5.0, 1e-12);
    assert_eq!(line_line(&x, &line(v(9.0, 0.0, 0.0), Vec3::X * 3.0)), LineLine::Coincident);
}

#[test]
fn sphere_intersections() {
    let s = Sphere::new(v(1.0, 2.0, 3.0), 5.0).unwrap();
    let through = line(v(-10.0, 2.0, 3.0), Vec3::X);
    let LineSphere::Two(p, q) = line_sphere(&through, &s) else { panic!() };
    vclose(p, v(-4.0, 2.0, 3.0), 1e-12);
    vclose(q, v(6.0, 2.0, 3.0), 1e-12);
    let touching = line(v(0.0, 7.0, 3.0), Vec3::X);
    let LineSphere::Tangent(p) = line_sphere(&touching, &s) else { panic!() };
    vclose(p, v(1.0, 7.0, 3.0), 1e-12);
    assert_eq!(line_sphere(&line(v(0.0, 8.0, 3.0), Vec3::X), &s), LineSphere::Miss);

    let PlaneSphere::Circle(c) = plane_sphere(&plane(0.0, 0.0, 2.0, 12.0), &s) else { panic!() };
    vclose(c.center, v(1.0, 2.0, 6.0), 1e-12);
    close(c.radius, 4.0, 1e-12);
    for p in c.points(12) {
        close(p.distance(s.center), 5.0, 1e-12);
        close(p.z, 6.0, 1e-12);
    }
    assert!(matches!(plane_sphere(&plane(0.0, 0.0, 1.0, 8.0), &s), PlaneSphere::Tangent(_)));
    assert_eq!(plane_sphere(&plane(0.0, 0.0, 1.0, 9.0), &s), PlaneSphere::Miss);

    let a = Sphere::new(Vec3::ZERO, 5.0).unwrap();
    let b = Sphere::new(v(6.0, 0.0, 0.0), 5.0).unwrap();
    let Some(PlaneSphere::Circle(c)) = sphere_sphere(&a, &b) else { panic!() };
    vclose(c.center, v(3.0, 0.0, 0.0), 1e-12);
    close(c.radius, 4.0, 1e-12);
    assert_eq!(sphere_sphere(&a, &Sphere::new(v(11.0, 0.0, 0.0), 5.0).unwrap()), None);
    assert_eq!(sphere_sphere(&a, &a), None);
}

#[test]
fn distances_and_angles() {
    let p = plane(2.0, -1.0, 2.0, 3.0);
    close(distance_point_plane(v(4.0, 1.0, 3.0), &p), 10.0 / 3.0, 1e-12);
    close(p.signed_distance(Vec3::ZERO), -1.0, 1e-12);
    let z = line(Vec3::ZERO, Vec3::Z);
    close(distance_point_line(v(3.0, 4.0, 9.0), &z), 5.0, 1e-12);
    let seg = Segment3 { a: Vec3::ZERO, b: Vec3::Z };
    close(distance_point_segment(v(0.0, 3.0, 5.0), &seg), 5.0, 1e-12);
    close(distance_line_line(&z, &line(v(2.0, 0.0, 0.0), Vec3::Y)), 2.0, 1e-12);
    close(distance_line_plane(&line(Vec3::ZERO, Vec3::X), &plane(0.0, 0.0, 1.0, 4.0)), 4.0, 1e-12);

    close(angle_between(Vec3::X, v(-1.0, 1.0, 0.0)).unwrap(), 3.0 * FRAC_PI_4, 1e-12);
    assert_eq!(angle_between(Vec3::X, Vec3::ZERO), None);
    close(
        angle_line_line(&line(Vec3::ZERO, Vec3::X), &line(Vec3::ZERO, v(-1.0, 1.0, 0.0))),
        FRAC_PI_4,
        1e-12,
    );
    let xy = plane(0.0, 0.0, 1.0, 0.0);
    close(angle_plane_plane(&xy, &plane(0.0, -1.0, -1.0, 0.0)), FRAC_PI_4, 1e-12);
    close(angle_line_plane(&z, &xy), FRAC_PI_2, 1e-12);
    close(angle_line_plane(&line(Vec3::ZERO, v(1.0, 0.0, 1.0)), &xy), FRAC_PI_4, 1e-12);
}

#[test]
fn projections_and_reflections() {
    let p = plane(0.0, 0.0, 2.0, 2.0); // z = 1
    vclose(project_on_plane(v(3.0, 4.0, 5.0), &p), v(3.0, 4.0, 1.0), 1e-12);
    vclose(reflect_point(v(3.0, 4.0, 5.0), &p), v(3.0, 4.0, -3.0), 1e-12);
    vclose(reflect_vector(v(1.0, 0.0, 1.0), &p), v(1.0, 0.0, -1.0), 1e-12);
    let l = line(v(0.0, 0.0, 3.0), v(1.0, 2.0, 2.0));
    let projected = project_line_on_plane(&l, &p).unwrap();
    assert!(p.contains(projected.at(0.0)) && p.contains(projected.at(5.0)));
    vclose(projected.dir, v(1.0, 2.0, 0.0), 1e-12);
    assert!(project_line_on_plane(&line(Vec3::ZERO, Vec3::Z), &p).is_err());
    let m = reflect_line(&l, &p);
    vclose(m.at(1.0), v(1.0, 2.0, -3.0), 1e-12);
    let other = plane(1.0, 0.0, 1.0, 4.0);
    let mirrored = reflect_plane(&other, &p);
    for q in [v(4.0, 0.0, 0.0), v(0.0, 7.0, 4.0), v(2.0, 1.0, 2.0)] {
        assert!(mirrored.contains(reflect_point(q, &p)));
    }
    vclose(
        reflect_point_in_line(v(1.0, 1.0, 7.0), &line(Vec3::ZERO, Vec3::Z)),
        v(-1.0, -1.0, 7.0),
        1e-12,
    );
    let s = reflect_sphere(&Sphere::new(v(0.0, 0.0, 4.0), 2.0).unwrap(), &p);
    vclose(s.center, v(0.0, 0.0, -2.0), 1e-12);
}

fn square(side: f64) -> Vec<Vec3> {
    vec![Vec3::ZERO, v(side, 0.0, 0.0), v(side, side, 0.0), v(0.0, side, 0.0)]
}

fn check_outward(solid: &Polyhedron) {
    let c = solid.vertices.iter().fold(Vec3::ZERO, |a, &p| a + p) / solid.vertices.len() as f64;
    for f in 0..solid.faces.len() {
        let on = solid.vertices[solid.faces[f][0]];
        assert!(solid.face_normal(f).dot(on - c) > 0.0, "flate {f} vender inn");
    }
}

#[test]
fn prisms_and_pyramids() {
    for height in [4.0, -4.0] {
        let box_ = Polyhedron::right_prism(&square(3.0), height).unwrap();
        close(box_.volume(), 36.0, 1e-12);
        close(box_.surface_area(), 66.0, 1e-12);
        assert_eq!((box_.vertices.len(), box_.faces.len(), box_.edges().len()), (8, 6, 12));
        check_outward(&box_);
    }
    // Skjevt prisme: volumet avhenger bare av høyden.
    close(Polyhedron::prism(&square(2.0), v(5.0, 1.0, 3.0)).unwrap().volume(), 12.0, 1e-12);
    let mut clockwise = square(6.0);
    clockwise.reverse();
    for base in [square(6.0), clockwise] {
        let p = Polyhedron::right_pyramid(&base, 4.0).unwrap();
        close(p.volume(), 48.0, 1e-12);
        close(p.surface_area(), 36.0 + 4.0 * 15.0, 1e-12);
        check_outward(&p);
    }
    let below = Polyhedron::pyramid(&square(3.0), v(0.0, 0.0, -2.0)).unwrap();
    close(below.volume(), 6.0, 1e-12);
    check_outward(&below);
    assert!(Polyhedron::pyramid(&square(3.0), v(1.0, 1.0, 0.0)).is_err());
    assert!(Polyhedron::prism(&square(3.0), v(1.0, 0.0, 0.0)).is_err());
    // L-formet grunnflate.
    let l = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]]
        .map(|[x, y]| v(x, y, 0.0));
    let prism = Polyhedron::right_prism(&l, 2.0).unwrap();
    close(prism.volume(), 6.0, 1e-12);
    close(prism.surface_area(), 6.0 + 16.0, 1e-12);
}

#[test]
fn regular_solids() {
    let a: f64 = 2.0;
    let s5 = 5f64.sqrt();
    let table = [
        (Regular::Tetrahedron, 4, 4, 6, a.powi(3) / (6.0 * 2f64.sqrt()), 3f64.sqrt() * a * a),
        (Regular::Cube, 8, 6, 12, a.powi(3), 6.0 * a * a),
        (Regular::Octahedron, 6, 8, 12, 2f64.sqrt() / 3.0 * a.powi(3), 2.0 * 3f64.sqrt() * a * a),
        (
            Regular::Dodecahedron,
            20,
            12,
            30,
            (15.0 + 7.0 * s5) / 4.0 * a.powi(3),
            3.0 * (25.0 + 10.0 * s5).sqrt() * a * a,
        ),
        (
            Regular::Icosahedron,
            12,
            20,
            30,
            5.0 * (3.0 + s5) / 12.0 * a.powi(3),
            5.0 * 3f64.sqrt() * a * a,
        ),
    ];
    for (kind, nv, nf, ne, volume, area) in table {
        let s = Polyhedron::regular(kind, v(1.0, 2.0, 3.0), a).unwrap();
        assert_eq!((s.vertices.len(), s.faces.len(), s.edges().len()), (nv, nf, ne), "{kind:?}");
        close(s.volume(), volume, 1e-9);
        close(s.surface_area(), area, 1e-9);
        check_outward(&s);
        for (i, j) in s.edges() {
            close(s.vertices[i].distance(s.vertices[j]), a, 1e-9);
        }

        let (p, q, toward) = (v(1.0, 0.0, 0.0), v(3.0, 0.0, 0.0), v(2.0, 5.0, 0.0));
        let on = Polyhedron::regular_on_edge(kind, p, q, toward).unwrap();
        close(on.volume(), volume, 1e-9);
        check_outward(&on);
        let face = on.face_points(0);
        assert!(face.iter().all(|w| w.z.abs() < 1e-9 && w.y > -1e-9), "{kind:?} {face:?}");
        assert!(face.iter().any(|w| w.distance(p) < 1e-9));
        assert!(face.iter().any(|w| w.distance(q) < 1e-9));
        assert!(on.vertices.iter().all(|w| w.z > -1e-9));
    }
    assert!(Polyhedron::regular(Regular::Cube, Vec3::ZERO, -1.0).is_err());
    let cube = Polyhedron::regular_on_edge(Regular::Cube, Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    assert!(cube.vertices.iter().any(|w| w.distance(v(1.0, 1.0, 1.0)) < 1e-9));
}

#[test]
fn round_solids() {
    let c = Cylinder::new(Vec3::ZERO, v(0.0, 3.0, 4.0), 2.0).unwrap();
    close(c.volume(), 20.0 * PI, 1e-12);
    close(c.surface_area(), 28.0 * PI, 1e-12);
    let k = Cone::new(Vec3::ZERO, v(0.0, 0.0, 4.0), 3.0).unwrap();
    close(k.volume(), 12.0 * PI, 1e-12);
    close(k.surface_area(), 24.0 * PI, 1e-12);
    close(k.slant_height(), 5.0, 1e-12);
    let s = Sphere::new(Vec3::ZERO, 3.0).unwrap();
    close(s.volume(), 36.0 * PI, 1e-12);
    close(s.area(), 36.0 * PI, 1e-12);
    let t = Polygon3::new(vec![Vec3::ZERO, v(3.0, 0.0, 0.0), v(0.0, 0.0, 4.0)]).unwrap();
    close(t.area(), 6.0, 1e-12);
    close(t.perimeter(), 12.0, 1e-12);
}

#[test]
fn view_box_clipping() {
    let view = ViewBox::cube(1.0);
    assert_eq!(view.edges().len(), 12);
    let s = view.clip_line(&line(Vec3::ZERO, v(1.0, 1.0, 1.0))).unwrap();
    vclose(s.a, v(-1.0, -1.0, -1.0), 1e-12);
    vclose(s.b, v(1.0, 1.0, 1.0), 1e-12);
    assert_eq!(view.clip_line(&line(v(0.0, 3.0, 0.0), Vec3::X)), None);
    let hexagon = view.clip_plane(&plane(1.0, 1.0, 1.0, 0.0));
    assert_eq!(hexagon.len(), 6);
    close(Polygon3::new(hexagon).unwrap().area(), 3.0 * 3f64.sqrt(), 1e-9);
    assert_eq!(view.clip_plane(&plane(0.0, 0.0, 1.0, 1.0)).len(), 4);
    assert!(view.clip_plane(&plane(0.0, 0.0, 1.0, 1.5)).is_empty());
    // Bare et hjørne.
    assert!(view.clip_plane(&plane(1.0, 1.0, 1.0, 3.0)).is_empty());
}
