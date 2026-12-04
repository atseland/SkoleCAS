//! Skjæringer, avstander, vinkler, projeksjoner og speilinger.
//!
//! Vinkler er i radianer. Vinkelen mellom linjer og plan er alltid i `[0, π/2]`.

use serde::{Deserialize, Serialize};
use skolecas_expr::msg;

use crate::geom::{coincide, parallel, tolerance};
use crate::{Circle3, Line3, Plane, Point3, Segment3, SpaceError, Sphere, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LinePlane {
    /// Ett skjæringspunkt, `line.at(t)`.
    Point {
        point: Point3,
        t: f64,
    },
    Parallel,
    /// Linjen ligger i planet.
    Contained,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PlanePlane {
    Line(Line3),
    Parallel,
    Coincident,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LineLine {
    Intersect(Point3),
    Parallel {
        distance: f64,
    },
    Coincident,
    /// Vindskeive linjer; `on_a` og `on_b` er de nærmeste punktene.
    Skew {
        distance: f64,
        on_a: Point3,
        on_b: Point3,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LineSphere {
    Miss,
    Tangent(Point3),
    /// I rekkefølge langs linjen.
    Two(Point3, Point3),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PlaneSphere {
    Miss,
    Tangent(Point3),
    Circle(Circle3),
}

pub fn line_plane(line: &Line3, plane: &Plane) -> LinePlane {
    let n = plane.unit_normal();
    let dir = line.dir.normalized().unwrap_or(Vec3::X);
    if n.dot(dir).abs() <= crate::EPS {
        return if plane.contains(line.point) { LinePlane::Contained } else { LinePlane::Parallel };
    }
    let t = (plane.d - plane.normal.dot(line.point)) / plane.normal.dot(line.dir);
    LinePlane::Point { point: line.at(t), t }
}

/// Skjæringen mellom et linjestykke og et plan; `None` hvis de ikke møtes i nøyaktig ett punkt.
pub fn segment_plane(segment: &Segment3, plane: &Plane) -> Option<Point3> {
    let line = segment.line().ok()?;
    match line_plane(&line, plane) {
        LinePlane::Point { point, t } if (-crate::EPS..=1.0 + crate::EPS).contains(&t) => {
            Some(point)
        }
        _ => None,
    }
}

pub fn plane_plane(a: &Plane, b: &Plane) -> PlanePlane {
    let (a, b) = (a.normalized(), b.normalized());
    if parallel(a.normal, b.normal) {
        return if b.contains(a.anchor()) { PlanePlane::Coincident } else { PlanePlane::Parallel };
    }
    let dir = a.normal.cross(b.normal);
    let point = (b.normal.cross(dir) * a.d + dir.cross(a.normal) * b.d) / dir.length_squared();
    PlanePlane::Line(Line3 { point, dir })
}

/// Punktene på `a` og `b` som ligger nærmest hverandre. For parallelle linjer velges `a.point`
/// og fotpunktet på `b`.
pub fn closest_points(a: &Line3, b: &Line3) -> (Point3, Point3) {
    if parallel(a.dir, b.dir) {
        return (a.point, project_on_line(a.point, b));
    }
    let n = a.dir.cross(b.dir);
    let w = b.point - a.point;
    let s = w.cross(b.dir).dot(n) / n.length_squared();
    let t = w.cross(a.dir).dot(n) / n.length_squared();
    (a.at(s), b.at(t))
}

pub fn line_line(a: &Line3, b: &Line3) -> LineLine {
    let (on_a, on_b) = closest_points(a, b);
    let distance = on_a.distance(on_b);
    let meets = distance <= tolerance(&[a.point, b.point, on_a, on_b]);
    match (parallel(a.dir, b.dir), meets) {
        (true, true) => LineLine::Coincident,
        (true, false) => LineLine::Parallel { distance },
        (false, true) => LineLine::Intersect(on_a.midpoint(on_b)),
        (false, false) => LineLine::Skew { distance, on_a, on_b },
    }
}

pub fn line_sphere(line: &Line3, sphere: &Sphere) -> LineSphere {
    let foot = project_on_line(sphere.center, line);
    let h = foot.distance(sphere.center);
    let tol = tolerance(&[sphere.center, foot]) + crate::EPS * sphere.radius;
    if (h - sphere.radius).abs() <= tol {
        return LineSphere::Tangent(foot);
    }
    if h > sphere.radius {
        return LineSphere::Miss;
    }
    let half = ((sphere.radius - h) * (sphere.radius + h)).sqrt();
    let u = line.dir.normalized().unwrap_or(Vec3::X);
    LineSphere::Two(foot - u * half, foot + u * half)
}

pub fn plane_sphere(plane: &Plane, sphere: &Sphere) -> PlaneSphere {
    let s = plane.signed_distance(sphere.center);
    let center = project_on_plane(sphere.center, plane);
    let tol = tolerance(&[sphere.center, center]) + crate::EPS * sphere.radius;
    if (s.abs() - sphere.radius).abs() <= tol {
        return PlaneSphere::Tangent(center);
    }
    if s.abs() > sphere.radius {
        return PlaneSphere::Miss;
    }
    let radius = ((sphere.radius - s.abs()) * (sphere.radius + s.abs())).sqrt();
    PlaneSphere::Circle(Circle3 { center, normal: plane.unit_normal(), radius })
}

/// Skjæringen mellom to kuler som er forskjellige. `None` hvis de ikke møtes (eller er
/// konsentriske); tangering gir `Tangent`.
pub fn sphere_sphere(a: &Sphere, b: &Sphere) -> Option<PlaneSphere> {
    if coincide(a.center, b.center) {
        return None;
    }
    let normal = b.center - a.center;
    // Radikalplanet: |x − c₁|² − r₁² = |x − c₂|² − r₂².
    let d = (b.center.length_squared() - a.center.length_squared() - b.radius * b.radius
        + a.radius * a.radius)
        / 2.0;
    match plane_sphere(&Plane { normal, d }, a) {
        PlaneSphere::Miss => None,
        hit => Some(hit),
    }
}

pub fn distance_point_plane(p: Point3, plane: &Plane) -> f64 {
    plane.signed_distance(p).abs()
}

pub fn distance_point_line(p: Point3, line: &Line3) -> f64 {
    p.distance(project_on_line(p, line))
}

pub fn distance_point_segment(p: Point3, segment: &Segment3) -> f64 {
    match segment.line() {
        Ok(line) => p.distance(line.at(line.parameter_of(p).clamp(0.0, 1.0))),
        Err(_) => p.distance(segment.a),
    }
}

pub fn distance_line_line(a: &Line3, b: &Line3) -> f64 {
    let (p, q) = closest_points(a, b);
    p.distance(q)
}

/// 0 når linjen skjærer planet.
pub fn distance_line_plane(line: &Line3, plane: &Plane) -> f64 {
    match line_plane(line, plane) {
        LinePlane::Parallel => distance_point_plane(line.point, plane),
        _ => 0.0,
    }
}

/// 0 når planene skjærer hverandre.
pub fn distance_plane_plane(a: &Plane, b: &Plane) -> f64 {
    match plane_plane(a, b) {
        PlanePlane::Parallel => distance_point_plane(a.anchor(), b),
        _ => 0.0,
    }
}

/// Vinkelen mellom to vektorer, i `[0, π]`. `None` hvis en av dem er null.
pub fn angle_between(a: Vec3, b: Vec3) -> Option<f64> {
    let (a, b) = (a.normalized()?, b.normalized()?);
    Some(a.cross(b).length().atan2(a.dot(b)))
}

fn acute(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b).abs())
}

pub fn angle_line_line(a: &Line3, b: &Line3) -> f64 {
    acute(a.dir, b.dir)
}

pub fn angle_plane_plane(a: &Plane, b: &Plane) -> f64 {
    acute(a.normal, b.normal)
}

pub fn angle_line_plane(line: &Line3, plane: &Plane) -> f64 {
    std::f64::consts::FRAC_PI_2 - acute(line.dir, plane.normal)
}

pub fn project_on_plane(p: Point3, plane: &Plane) -> Point3 {
    p - plane.normal * ((plane.normal.dot(p) - plane.d) / plane.normal.length_squared())
}

pub fn project_on_line(p: Point3, line: &Line3) -> Point3 {
    line.at(line.parameter_of(p))
}

/// Projeksjonen av en linje ned i et plan. Feiler når linjen står vinkelrett på planet.
pub fn project_line_on_plane(line: &Line3, plane: &Plane) -> Result<Line3, SpaceError> {
    if parallel(line.dir, plane.normal) {
        return Err(SpaceError::Degenerate(msg!("space.perpendicularLine")));
    }
    let dir = reflect_vector(line.dir, plane).midpoint(line.dir);
    Line3::new(project_on_plane(line.point, plane), dir)
}

pub fn reflect_point(p: Point3, plane: &Plane) -> Point3 {
    project_on_plane(p, plane) * 2.0 - p
}

/// Speiler en retningsvektor (forskyvningen til planet spiller ingen rolle).
pub fn reflect_vector(v: Vec3, plane: &Plane) -> Vec3 {
    v - plane.normal * (2.0 * plane.normal.dot(v) / plane.normal.length_squared())
}

pub fn reflect_line(line: &Line3, plane: &Plane) -> Line3 {
    Line3 { point: reflect_point(line.point, plane), dir: reflect_vector(line.dir, plane) }
}

pub fn reflect_plane(mirrored: &Plane, mirror: &Plane) -> Plane {
    let normal = reflect_vector(mirrored.normal, mirror);
    Plane { normal, d: normal.dot(reflect_point(mirrored.anchor(), mirror)) }
}

pub fn reflect_sphere(sphere: &Sphere, mirror: &Plane) -> Sphere {
    Sphere { center: reflect_point(sphere.center, mirror), radius: sphere.radius }
}

pub fn reflect_point_in_line(p: Point3, line: &Line3) -> Point3 {
    project_on_line(p, line) * 2.0 - p
}
