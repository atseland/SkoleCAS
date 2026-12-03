//! Grunnleggende geometriske objekter: linje, plan, kule, sirkel, linjestykke og mangekant.

use serde::{Deserialize, Serialize};

use crate::{Point3, SpaceError, Vec3};

/// Relativ toleranse for «parallell», «ligger i» og «tangerer».
pub const EPS: f64 = 1e-9;

/// Linje gjennom `point` med retningsvektor `dir` (ikke nødvendigvis normert, aldri null når den
/// er laget med konstruktørene).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line3 {
    pub point: Point3,
    pub dir: Vec3,
}

impl Line3 {
    pub fn new(point: Point3, dir: Vec3) -> Result<Self, SpaceError> {
        if !point.is_finite() || dir.normalized().is_none() {
            return Err(SpaceError::Degenerate("linjen trenger en retningsvektor ulik null"));
        }
        Ok(Line3 { point, dir })
    }

    pub fn through(a: Point3, b: Point3) -> Result<Self, SpaceError> {
        if coincide(a, b) {
            return Err(SpaceError::Degenerate("punktene på linjen må være forskjellige"));
        }
        Line3::new(a, b - a)
    }

    /// Punktet `point + t·dir`.
    pub fn at(&self, t: f64) -> Point3 {
        self.point + self.dir * t
    }

    /// Parameteren til fotpunktet for normalen fra `p`.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        (p - self.point).dot(self.dir) / self.dir.length_squared()
    }
}

/// Planet `normal · x = d`. Normalvektoren beholder lengden den ble gitt med.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    pub normal: Vec3,
    pub d: f64,
}

impl Plane {
    pub fn new(normal: Vec3, d: f64) -> Result<Self, SpaceError> {
        if !d.is_finite() || normal.normalized().is_none() {
            return Err(SpaceError::Degenerate("planet trenger en normalvektor ulik null"));
        }
        Ok(Plane { normal, d })
    }

    /// Planet `ax + by + cz = d`.
    pub fn from_coefficients(a: f64, b: f64, c: f64, d: f64) -> Result<Self, SpaceError> {
        Plane::new(Vec3::new(a, b, c), d)
    }

    pub fn point_normal(point: Point3, normal: Vec3) -> Result<Self, SpaceError> {
        Plane::new(normal, normal.dot(point))
    }

    /// Planet gjennom `point` utspent av to retningsvektorer.
    pub fn point_directions(point: Point3, u: Vec3, v: Vec3) -> Result<Self, SpaceError> {
        if parallel(u, v) {
            return Err(SpaceError::Degenerate("retningsvektorene må ikke være parallelle"));
        }
        Plane::point_normal(point, u.cross(v))
    }

    pub fn through_points(a: Point3, b: Point3, c: Point3) -> Result<Self, SpaceError> {
        if parallel(b - a, c - a) {
            return Err(SpaceError::Degenerate("de tre punktene ligger på linje"));
        }
        Plane::point_directions(a, b - a, c - a)
    }

    pub fn unit_normal(&self) -> Vec3 {
        self.normal.normalized().unwrap_or(Vec3::Z)
    }

    /// Samme plan med normalvektor av lengde 1.
    pub fn normalized(&self) -> Plane {
        let len = self.normal.length();
        Plane { normal: self.normal / len, d: self.d / len }
    }

    /// Punktet i planet nærmest origo.
    pub fn anchor(&self) -> Point3 {
        self.normal * (self.d / self.normal.length_squared())
    }

    /// Avstand med fortegn: positiv på siden normalvektoren peker mot.
    pub fn signed_distance(&self, p: Point3) -> f64 {
        (self.normal.dot(p) - self.d) / self.normal.length()
    }

    pub fn contains(&self, p: Point3) -> bool {
        self.signed_distance(p).abs() <= tolerance(&[p, self.anchor()])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sphere {
    pub center: Point3,
    pub radius: f64,
}

impl Sphere {
    pub fn new(center: Point3, radius: f64) -> Result<Self, SpaceError> {
        if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err(SpaceError::Degenerate("radien i en kule må være positiv"));
        }
        Ok(Sphere { center, radius })
    }

    pub fn volume(&self) -> f64 {
        4.0 / 3.0 * std::f64::consts::PI * self.radius.powi(3)
    }

    pub fn area(&self) -> f64 {
        4.0 * std::f64::consts::PI * self.radius * self.radius
    }
}

/// Sirkel i rommet; `normal` er enhetsnormalen til planet den ligger i.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Circle3 {
    pub center: Point3,
    pub normal: Vec3,
    pub radius: f64,
}

impl Circle3 {
    pub fn new(center: Point3, normal: Vec3, radius: f64) -> Result<Self, SpaceError> {
        let normal = normal
            .normalized()
            .ok_or(SpaceError::Degenerate("sirkelen trenger en normalvektor ulik null"))?;
        if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err(SpaceError::Degenerate("radien i en sirkel må være positiv"));
        }
        Ok(Circle3 { center, normal, radius })
    }

    /// Punktet i vinkelen `angle` (radianer).
    pub fn at(&self, angle: f64) -> Point3 {
        let (u, v) = self.normal.orthonormal_basis().unwrap_or((Vec3::X, Vec3::Y));
        self.center + (u * angle.cos() + v * angle.sin()) * self.radius
    }

    /// Lukket polylinje med `segments` kanter (siste punkt er lik det første).
    pub fn points(&self, segments: usize) -> Vec<Point3> {
        let n = segments.max(3);
        (0..=n).map(|i| self.at(std::f64::consts::TAU * (i % n) as f64 / n as f64)).collect()
    }

    pub fn circumference(&self) -> f64 {
        std::f64::consts::TAU * self.radius
    }

    pub fn area(&self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Segment3 {
    pub a: Point3,
    pub b: Point3,
}

impl Segment3 {
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    pub fn midpoint(&self) -> Point3 {
        self.a.midpoint(self.b)
    }

    pub fn line(&self) -> Result<Line3, SpaceError> {
        Line3::through(self.a, self.b)
    }
}

/// Plan mangekant; hjørnene i rekkefølge langs randen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon3 {
    pub vertices: Vec<Point3>,
}

impl Polygon3 {
    /// Krever minst tre hjørner i samme plan og et areal større enn null.
    pub fn new(vertices: Vec<Point3>) -> Result<Self, SpaceError> {
        if vertices.len() < 3 || vertices.iter().any(|v| !v.is_finite()) {
            return Err(SpaceError::Degenerate("en mangekant trenger minst tre hjørner"));
        }
        let polygon = Polygon3 { vertices };
        let plane = polygon.plane()?;
        let tol = tolerance(&polygon.vertices).max(EPS.sqrt() * polygon.size());
        if polygon.vertices.iter().any(|&v| plane.signed_distance(v).abs() > tol) {
            return Err(SpaceError::Degenerate("hjørnene i mangekanten ligger ikke i samme plan"));
        }
        Ok(polygon)
    }

    /// Arealvektoren (Newell): lengden er arealet, retningen er normalen sett mot omløpet.
    pub fn area_vector(&self) -> Vec3 {
        area_vector(&self.vertices)
    }

    pub fn area(&self) -> f64 {
        self.area_vector().length()
    }

    pub fn perimeter(&self) -> f64 {
        let n = self.vertices.len();
        (0..n).map(|i| self.vertices[i].distance(self.vertices[(i + 1) % n])).sum()
    }

    /// Gjennomsnittet av hjørnene.
    pub fn vertex_centroid(&self) -> Point3 {
        mean(&self.vertices)
    }

    pub fn plane(&self) -> Result<Plane, SpaceError> {
        let n = self.area_vector();
        if n.length() <= EPS * self.size().powi(2) {
            return Err(SpaceError::Degenerate("mangekanten har ikke noe areal"));
        }
        Plane::point_normal(self.vertex_centroid(), n.normalized().unwrap_or(Vec3::Z))
    }

    /// Største avstand fra tyngdepunktet til et hjørne.
    fn size(&self) -> f64 {
        let c = self.vertex_centroid();
        self.vertices.iter().map(|v| v.distance(c)).fold(0.0, f64::max)
    }
}

pub(crate) fn mean(points: &[Point3]) -> Point3 {
    points.iter().fold(Vec3::ZERO, |acc, &p| acc + p) / points.len().max(1) as f64
}

pub(crate) fn area_vector(vertices: &[Point3]) -> Vec3 {
    let c = mean(vertices);
    let n = vertices.len();
    (0..n).fold(Vec3::ZERO, |acc, i| acc + (vertices[i] - c).cross(vertices[(i + 1) % n] - c)) * 0.5
}

/// Absolutt toleranse som passer til størrelsen på koordinatene.
pub(crate) fn tolerance(points: &[Point3]) -> f64 {
    EPS * (1.0 + points.iter().map(|p| p.max_abs()).fold(0.0, f64::max))
}

pub(crate) fn coincide(a: Point3, b: Point3) -> bool {
    a.distance(b) <= tolerance(&[a, b])
}

/// Er vektorene parallelle (nullvektoren er parallell med alt)?
pub fn parallel(a: Vec3, b: Vec3) -> bool {
    match (a.normalized(), b.normalized()) {
        (Some(a), Some(b)) => a.cross(b).length() <= EPS,
        _ => true,
    }
}
