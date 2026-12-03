//! Utregnede verdier i rommet, og oppslagene som leser både plane og romlige objekter.

use serde::{Deserialize, Serialize};
use skolecas_expr::{Env, Expr, eval_f64};
use skolecas_space::{Circle3, Cone, Cylinder, Line3, Plane, Point3, Polyhedron, Sphere, Vec3};

use crate::GeoValue;
use crate::geom::Point2;

/// En romfigur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Solid {
    Polyhedron(Polyhedron),
    Cylinder(Cylinder),
    Cone(Cone),
}

impl Solid {
    pub fn volume(&self) -> f64 {
        match self {
            Solid::Polyhedron(p) => p.volume(),
            Solid::Cylinder(c) => c.volume(),
            Solid::Cone(c) => c.volume(),
        }
    }

    pub fn surface_area(&self) -> f64 {
        match self {
            Solid::Polyhedron(p) => p.surface_area(),
            Solid::Cylinder(c) => c.surface_area(),
            Solid::Cone(c) => c.surface_area(),
        }
    }
}

/// Verdien til et 3D-objekt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SpaceValue {
    Point(Point3),
    Vector {
        start: Point3,
        end: Point3,
    },
    Line(Line3),
    Segment {
        a: Point3,
        b: Point3,
    },
    Plane(Plane),
    Sphere(Sphere),
    Circle(Circle3),
    Polygon(Vec<Point3>),
    Solid(Solid),
    /// En flate gitt ved definisjonen; nettet lages når den tegnes.
    Surface,
    /// En parameterkurve gitt ved definisjonen.
    Curve,
}

impl SpaceValue {
    pub(crate) fn is_finite(&self) -> bool {
        match self {
            SpaceValue::Point(p) => p.is_finite(),
            SpaceValue::Vector { start, end } => start.is_finite() && end.is_finite(),
            SpaceValue::Segment { a, b } => a.is_finite() && b.is_finite(),
            SpaceValue::Line(l) => l.point.is_finite() && l.dir.is_finite(),
            SpaceValue::Plane(p) => p.normal.is_finite() && p.d.is_finite(),
            SpaceValue::Sphere(s) => s.center.is_finite() && s.radius.is_finite(),
            SpaceValue::Circle(c) => c.center.is_finite() && c.radius.is_finite(),
            SpaceValue::Polygon(p) => p.iter().all(|v| v.is_finite()),
            SpaceValue::Solid(s) => s.volume().is_finite() && s.surface_area().is_finite(),
            SpaceValue::Surface | SpaceValue::Curve => true,
        }
    }
}

/// Et punkt i planet ligger i xy-planet.
pub(crate) fn lift(p: Point2) -> Point3 {
    Vec3::new(p.x, p.y, 0.0)
}

pub(crate) fn eval_triple(items: &[Expr], env: &dyn Env) -> Option<Point3> {
    let mut v = [0.0; 3];
    // To koordinater er et punkt i xy-planet.
    if !(2..=3).contains(&items.len()) {
        return None;
    }
    for (slot, item) in v.iter_mut().zip(items) {
        *slot = eval_f64(item, env).ok().filter(|v| v.is_finite())?;
    }
    Some(Vec3::from(v))
}

pub(crate) fn point(value: &GeoValue) -> Option<Point3> {
    match value {
        GeoValue::Point(p) => Some(lift(*p)),
        GeoValue::Space(SpaceValue::Point(p)) => Some(*p),
        _ => None,
    }
}

pub(crate) fn vector(value: &GeoValue) -> Option<Vec3> {
    match value {
        GeoValue::Vector { start, end } => Some(lift(*end) - lift(*start)),
        GeoValue::Space(SpaceValue::Vector { start, end }) => Some(*end - *start),
        _ => None,
    }
}

/// En rett kurve: linjen den ligger på, og parameterintervallet den dekker.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Straight {
    pub line: Line3,
    pub min: f64,
    pub max: f64,
}

impl Straight {
    pub fn contains(&self, p: Point3) -> bool {
        let t = self.line.parameter_of(p);
        (self.min - 1e-9..=self.max + 1e-9).contains(&t)
    }
}

pub(crate) fn straight(value: &GeoValue) -> Option<Straight> {
    let whole = |line: Line3| Straight { line, min: f64::NEG_INFINITY, max: f64::INFINITY };
    match value {
        GeoValue::Space(SpaceValue::Line(l)) => Some(whole(*l)),
        GeoValue::Space(SpaceValue::Segment { a, b }) => {
            Some(Straight { line: Line3::through(*a, *b).ok()?, min: 0.0, max: 1.0 })
        }
        GeoValue::Line(_) | GeoValue::Segment { .. } | GeoValue::Ray { .. } => {
            let l = value.as_linear()?;
            let line = Line3::new(lift(l.origin), lift(l.dir)).ok()?;
            Some(Straight { line, min: l.min, max: l.max })
        }
        _ => None,
    }
}

pub(crate) fn plane(value: &GeoValue) -> Option<Plane> {
    match value {
        GeoValue::Space(SpaceValue::Plane(p)) => Some(*p),
        _ => None,
    }
}

pub(crate) fn sphere(value: &GeoValue) -> Option<Sphere> {
    match value {
        GeoValue::Space(SpaceValue::Sphere(s)) => Some(*s),
        _ => None,
    }
}

pub(crate) fn polygon(value: &GeoValue) -> Option<Vec<Point3>> {
    match value {
        GeoValue::Polygon(p) => Some(p.iter().map(|p| lift(*p)).collect()),
        GeoValue::Space(SpaceValue::Polygon(p)) => Some(p.clone()),
        _ => None,
    }
}

pub(crate) fn circle(value: &GeoValue) -> Option<Circle3> {
    match value {
        GeoValue::Circle { center, radius } => Circle3::new(lift(*center), Vec3::Z, *radius).ok(),
        GeoValue::Space(SpaceValue::Circle(c)) => Some(*c),
        _ => None,
    }
}
