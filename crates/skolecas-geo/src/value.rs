//! Utregnede verdier.

use serde::{Deserialize, Serialize};

use crate::geom::{self, Affine, Linear, Point2, Vec2};

/// En rett linje, både som `a·x + b·y + c = 0` (med `a² + b² = 1`) og parametrisk
/// `origin + t·dir`. `dir` bevarer lengden fra konstruksjonen, slik at parametre følger med.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub origin: Point2,
    pub dir: Vec2,
}

impl Line {
    /// `None` når retningen er nullvektoren.
    pub fn new(origin: Point2, dir: Vec2) -> Option<Line> {
        let n = dir.unit()?.perp();
        Some(Line { a: n.x, b: n.y, c: -n.dot(origin), origin, dir })
    }

    pub fn through(p: Point2, q: Point2) -> Option<Line> {
        if p.coincides(q) {
            return None;
        }
        Line::new(p, q - p)
    }

    pub fn linear(&self) -> Linear {
        Linear { origin: self.origin, dir: self.dir, min: f64::NEG_INFINITY, max: f64::INFINITY }
    }
}

/// Hvor en vinkel skal tegnes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AngleArc {
    pub vertex: Point2,
    /// Retningsvinkelen til første vinkelbein.
    pub start: f64,
}

/// En vinkel i radianer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AngleValue {
    pub radians: f64,
    /// `None` for rene vinkeltall (`30°`).
    pub arc: Option<AngleArc>,
}

/// Den utregnede verdien til et objekt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeoValue {
    Point(Point2),
    Line(Line),
    Segment {
        start: Point2,
        end: Point2,
    },
    Ray {
        origin: Point2,
        dir: Vec2,
    },
    Circle {
        center: Point2,
        radius: f64,
    },
    Polygon(Vec<Point2>),
    Vector {
        start: Point2,
        end: Point2,
    },
    Number(f64),
    Angle(AngleValue),
    /// En definert funksjon; regnes ut med [`crate::Construction::eval_function`].
    Function,
    /// Implisitt kurve eller ulikhet; tegnes med [`crate::Construction::curves`].
    Implicit,
    /// Parameterkurve over `[from, to]`.
    Curve {
        from: f64,
        to: f64,
    },
    List(Vec<GeoValue>),
    Text(String),
    // --- 3d ---
    Space(crate::SpaceValue),
    // --- conic ---
    Conic(crate::Conic),
    // --- matrix ---
    Matrix(Vec<Vec<f64>>),
    // --- locus ---
    /// Geometrisk sted som polylinjer.
    Locus(Vec<Vec<Point2>>),
    // --- dynamics ---
    Arc(crate::ArcValue),
    Undefined,
}

impl GeoValue {
    pub fn is_defined(&self) -> bool {
        !matches!(self, GeoValue::Undefined)
    }

    pub fn as_point(&self) -> Option<Point2> {
        match self {
            GeoValue::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// Tallverdien: tall, vinkel (radianer) eller lengden til et linjestykke.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            GeoValue::Number(v) => Some(*v),
            GeoValue::Angle(a) => Some(a.radians),
            GeoValue::Segment { start, end } => Some(start.distance(*end)),
            _ => None,
        }
    }

    pub fn as_circle(&self) -> Option<(Point2, f64)> {
        match self {
            GeoValue::Circle { center, radius } => Some((*center, *radius)),
            _ => None,
        }
    }

    pub fn as_polygon(&self) -> Option<&[Point2]> {
        match self {
            GeoValue::Polygon(p) => Some(p),
            _ => None,
        }
    }

    /// Linje, stråle, linjestykke eller vektor som parametrisert rett kurve.
    pub fn as_linear(&self) -> Option<Linear> {
        match self {
            GeoValue::Line(l) => Some(l.linear()),
            GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => {
                Some(geom::segment(*start, *end))
            }
            GeoValue::Ray { origin, dir } => {
                Some(Linear { origin: *origin, dir: *dir, min: 0.0, max: f64::INFINITY })
            }
            _ => None,
        }
    }

    /// Avstanden fra `p` til den tegnede formen (randen for sirkler og mangekanter).
    pub fn distance_to(&self, p: Point2) -> Option<f64> {
        match self {
            GeoValue::Point(q) => Some(p.distance(*q)),
            GeoValue::Circle { center, radius } => Some((p.distance(*center) - radius).abs()),
            // --- dynamics ---
            GeoValue::Arc(a) => Some(a.distance(p)),
            // --- conic ---
            GeoValue::Conic(c) => c.distance(p),
            // --- locus ---
            GeoValue::Locus(lines) => lines
                .iter()
                .flat_map(|line| line.windows(2))
                .map(|w| geom::segment(w[0], w[1]).distance(p))
                .min_by(f64::total_cmp),
            GeoValue::Polygon(points) => geom::edges(points)
                .map(|(a, b)| geom::segment(a, b).distance(p))
                .min_by(f64::total_cmp),
            _ => self.as_linear().map(|l| l.distance(p)),
        }
    }

    pub(crate) fn transformed(&self, map: &Affine) -> GeoValue {
        match self {
            GeoValue::Point(p) => GeoValue::Point(map.point(*p)),
            GeoValue::Line(l) => Line::new(map.point(l.origin), map.vector(l.dir))
                .map_or(GeoValue::Undefined, GeoValue::Line),
            GeoValue::Segment { start, end } => {
                GeoValue::Segment { start: map.point(*start), end: map.point(*end) }
            }
            GeoValue::Vector { start, end } => {
                GeoValue::Vector { start: map.point(*start), end: map.point(*end) }
            }
            GeoValue::Ray { origin, dir } => match map.vector(*dir) {
                d if d.unit().is_some() => GeoValue::Ray { origin: map.point(*origin), dir: d },
                _ => GeoValue::Undefined,
            },
            GeoValue::Circle { center, radius } => {
                GeoValue::Circle { center: map.point(*center), radius: radius * map.scale() }
            }
            GeoValue::Polygon(p) => GeoValue::Polygon(p.iter().map(|q| map.point(*q)).collect()),
            // --- conic ---
            GeoValue::Conic(c) => c.transformed(map).map_or(GeoValue::Undefined, GeoValue::Conic),
            // --- dynamics ---
            GeoValue::Arc(a) => a.transformed(map).map_or(GeoValue::Undefined, GeoValue::Arc),
            _ => GeoValue::Undefined,
        }
    }

    /// Gjør ikke-endelige resultater om til [`GeoValue::Undefined`].
    pub(crate) fn finite(self) -> GeoValue {
        let ok = match &self {
            GeoValue::Point(p) => p.is_finite(),
            GeoValue::Line(l) => l.origin.is_finite() && l.dir.is_finite() && l.c.is_finite(),
            GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => {
                start.is_finite() && end.is_finite()
            }
            GeoValue::Ray { origin, dir } => origin.is_finite() && dir.is_finite(),
            GeoValue::Circle { center, radius } => center.is_finite() && radius.is_finite(),
            GeoValue::Polygon(p) => p.iter().all(|q| q.is_finite()),
            GeoValue::Number(v) => v.is_finite(),
            // --- matrix ---
            GeoValue::Matrix(rows) => rows.iter().flatten().all(|v| v.is_finite()),
            GeoValue::Angle(a) => a.radians.is_finite(),
            GeoValue::Curve { from, to } => from.is_finite() && to.is_finite(),
            // --- 3d ---
            GeoValue::Space(v) => v.is_finite(),
            // --- conic ---
            GeoValue::Conic(c) => c.is_finite(),
            // --- dynamics ---
            GeoValue::Arc(a) => a.is_finite(),
            GeoValue::Function
            | GeoValue::Locus(_)
            | GeoValue::Implicit
            | GeoValue::List(_)
            | GeoValue::Text(_)
            | GeoValue::Undefined => true,
        };
        if ok { self } else { GeoValue::Undefined }
    }
}
