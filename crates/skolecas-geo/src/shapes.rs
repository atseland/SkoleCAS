//! Trekantens merkelinjer og -punkter, sirkelbuer, sektorer og passer.

use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::construction::State;
use crate::geom::{self, Affine, Point2, Vec2};
use crate::{Definition, GeoError, GeoValue, ObjectId, ObjectKind};

/// Konstruksjonene i denne modulen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShapeDef {
    /// Tyngdepunktet i trekanten.
    Centroid {
        points: [ObjectId; 3],
    },
    /// Tyngdepunktet i en mangekant.
    CentroidPolygon {
        polygon: ObjectId,
    },
    /// Medianen fra det første hjørnet til midten av motstående side.
    Median {
        points: [ObjectId; 3],
    },
    /// Sentrum i den omskrevne sirkelen.
    Circumcenter {
        points: [ObjectId; 3],
    },
    /// Sentrum i den innskrevne sirkelen.
    Incenter {
        points: [ObjectId; 3],
    },
    Incircle {
        points: [ObjectId; 3],
    },
    /// Buen med sentrum i det første punktet, fra det andre mot klokka til retningen mot det tredje.
    Arc {
        points: [ObjectId; 3],
    },
    Sector {
        points: [ObjectId; 3],
    },
    /// Buen fra det første punktet gjennom det andre til det tredje.
    ArcThrough {
        points: [ObjectId; 3],
    },
    SectorThrough {
        points: [ObjectId; 3],
    },
    /// Halvsirkelen over linjestykket: mot klokka fra det andre punktet til det første.
    Semicircle {
        points: [ObjectId; 2],
    },
    /// Passer: sirkelen om `center` med avstanden mellom to punkter som radius.
    Compass {
        points: [ObjectId; 3],
    },
    CompassSegment {
        segment: ObjectId,
        center: ObjectId,
    },
}

/// En sirkelbue eller sektor: mot klokka fra `start`, `sweep` radianer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ArcValue {
    pub center: Point2,
    pub radius: f64,
    pub start: f64,
    pub sweep: f64,
    /// Radiene hører med, og flaten kan fylles.
    pub sector: bool,
}

impl ArcValue {
    /// Punktet andelen `t` av veien langs buen.
    pub fn at(&self, t: f64) -> Point2 {
        self.center + Point2::polar(self.start + t * self.sweep) * self.radius
    }

    pub fn length(&self) -> f64 {
        self.radius * self.sweep
    }

    pub fn area(&self) -> f64 {
        self.radius * self.radius * self.sweep / 2.0
    }

    pub fn perimeter(&self) -> f64 {
        if self.sector { self.length() + 2.0 * self.radius } else { self.length() }
    }

    /// Hvor langt rundt fra `start` retningen mot `p` ligger, i `[0, 2π)`.
    fn turn(&self, p: Point2) -> f64 {
        ((p - self.center).angle() - self.start).rem_euclid(TAU)
    }

    /// Ligger retningen mot `p` innenfor buen?
    pub fn spans(&self, p: Point2) -> bool {
        let turn = self.turn(p);
        turn <= self.sweep + 1e-9 || turn >= TAU - 1e-9
    }

    /// Andelen av buen nærmest `p`.
    pub fn project(&self, p: Point2) -> f64 {
        if self.sweep <= 0.0 {
            return 0.0;
        }
        if self.spans(p) {
            let turn = self.turn(p);
            return if turn > self.sweep + 1e-9 { 0.0 } else { (turn / self.sweep).min(1.0) };
        }
        if self.at(0.0).distance(p) <= self.at(1.0).distance(p) { 0.0 } else { 1.0 }
    }

    /// Avstanden fra `p` til det som tegnes.
    pub fn distance(&self, p: Point2) -> f64 {
        let arc = self.at(self.project(p)).distance(p);
        if !self.sector {
            return arc;
        }
        [self.at(0.0), self.at(1.0)]
            .iter()
            .map(|end| geom::segment(self.center, *end).distance(p))
            .fold(arc, f64::min)
    }

    /// Ligger `p` inne i sektoren?
    pub fn contains(&self, p: Point2) -> bool {
        self.sector && p.distance(self.center) <= self.radius && self.spans(p)
    }

    pub(crate) fn transformed(&self, map: &Affine) -> Option<ArcValue> {
        let center = map.point(self.center);
        let first = map.point(self.at(0.0)) - center;
        let middle = map.point(self.at(0.5)) - center;
        // Speilinger snur omløpsretningen; da begynner buen i den andre enden.
        let keeps = first.x * middle.y - first.y * middle.x >= 0.0;
        let start = if keeps { first } else { map.point(self.at(1.0)) - center };
        (start.norm() > 0.0).then(|| ArcValue {
            center,
            radius: self.radius * map.scale(),
            start: start.angle(),
            ..*self
        })
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.center.is_finite()
            && self.radius.is_finite()
            && self.start.is_finite()
            && self.sweep.is_finite()
    }
}

fn arc(center: Point2, from: Point2, to: Point2, sector: bool) -> Option<ArcValue> {
    if center.coincides(from) || center.coincides(to) {
        return None;
    }
    Some(ArcValue {
        center,
        radius: center.distance(from),
        start: (from - center).angle(),
        sweep: geom::ccw_angle(from - center, to - center),
        sector,
    })
}

/// Buen fra `a` gjennom `b` til `c`.
fn arc_through(a: Point2, b: Point2, c: Point2, sector: bool) -> Option<ArcValue> {
    let (center, _) = geom::circumcircle(a, b, c)?;
    let forward =
        geom::ccw_angle(a - center, b - center) <= geom::ccw_angle(a - center, c - center);
    if forward { arc(center, a, c, sector) } else { arc(center, c, a, sector) }
}

/// Sentrum og radius i den innskrevne sirkelen.
fn incircle(a: Point2, b: Point2, c: Point2) -> Option<(Point2, f64)> {
    let (la, lb, lc) = (b.distance(c), c.distance(a), a.distance(b));
    let around = la + lb + lc;
    let area = geom::signed_area(&[a, b, c]).abs();
    if area <= 1e-12 * around * around {
        return None;
    }
    let center = (a * la + b * lb + c * lc) * (1.0 / around);
    Some((center, 2.0 * area / around))
}

/// Flatens tyngdepunkt; for en flate uten areal snittet av hjørnene.
fn polygon_centroid(points: &[Point2]) -> Option<Point2> {
    let mean = points.iter().fold(Point2::new(0.0, 0.0), |sum, p| sum + *p)
        * (1.0 / points.len().max(1) as f64);
    let area = geom::signed_area(points);
    let spread = points.iter().map(|p| p.distance(mean)).fold(0.0, f64::max);
    if area.abs() <= 1e-12 * spread * spread {
        return (!points.is_empty()).then_some(mean);
    }
    let mut sum = Point2::new(0.0, 0.0);
    for (p, q) in geom::edges(points) {
        // Regnet fra snittet, så store koordinater ikke spiser presisjonen.
        let (p, q): (Vec2, Vec2) = (p - mean, q - mean);
        sum = sum + (p + q) * (p.x * q.y - q.x * p.y);
    }
    Some(mean + sum * (1.0 / (6.0 * area)))
}

impl ShapeDef {
    pub(crate) fn object_parents(&self) -> Vec<ObjectId> {
        use ShapeDef as S;
        match self {
            S::Centroid { points }
            | S::Median { points }
            | S::Circumcenter { points }
            | S::Incenter { points }
            | S::Incircle { points }
            | S::Arc { points }
            | S::Sector { points }
            | S::ArcThrough { points }
            | S::SectorThrough { points }
            | S::Compass { points } => points.to_vec(),
            S::CentroidPolygon { polygon } => vec![*polygon],
            S::Semicircle { points } => points.to_vec(),
            S::CompassSegment { segment, center } => vec![*segment, *center],
        }
    }

    /// Variantnavnet i verktøydefinisjonen.
    pub(crate) fn tag(&self) -> &'static str {
        use ShapeDef as S;
        match self {
            S::Centroid { .. } => "Centroid",
            S::CentroidPolygon { .. } => "CentroidPolygon",
            S::Median { .. } => "TriangleMedian",
            S::Circumcenter { .. } => "Circumcenter",
            S::Incenter { .. } => "Incenter",
            S::Incircle { .. } => "Incircle",
            S::Arc { .. } => "Arc",
            S::Sector { .. } => "Sector",
            S::ArcThrough { .. } => "ArcThrough",
            S::SectorThrough { .. } => "SectorThrough",
            S::Semicircle { .. } => "Semicircle",
            S::Compass { .. } => "Compass",
            S::CompassSegment { .. } => "CompassSegment",
        }
    }

    pub(crate) fn assemble(tag: &str, o: &[ObjectId]) -> Option<ShapeDef> {
        use ShapeDef as S;
        let three = || <[ObjectId; 3]>::try_from(o).ok();
        let two = || <[ObjectId; 2]>::try_from(o).ok();
        Some(match tag {
            "Centroid" => S::Centroid { points: three()? },
            "CentroidPolygon" => S::CentroidPolygon { polygon: *o.first()? },
            "TriangleMedian" => S::Median { points: three()? },
            "Circumcenter" => S::Circumcenter { points: three()? },
            "Incenter" => S::Incenter { points: three()? },
            "Incircle" => S::Incircle { points: three()? },
            "Arc" => S::Arc { points: three()? },
            "Sector" => S::Sector { points: three()? },
            "ArcThrough" => S::ArcThrough { points: three()? },
            "SectorThrough" => S::SectorThrough { points: three()? },
            "Semicircle" => S::Semicircle { points: two()? },
            "Compass" => S::Compass { points: three()? },
            "CompassSegment" => S::CompassSegment { segment: o[0], center: *o.get(1)? },
            _ => return None,
        })
    }
}

/// Typen konstruksjonen gir, når argumentene passer.
pub(crate) fn analyze(state: &State, def: &ShapeDef) -> Result<ObjectKind, GeoError> {
    use ObjectKind as K;
    use ShapeDef as S;
    let need = |id: ObjectId, ok: K| -> Result<(), GeoError> {
        let o = state.get(id)?;
        if o.kind == ok {
            Ok(())
        } else {
            Err(GeoError::WrongType { name: o.name.clone(), found: o.kind })
        }
    };
    match def {
        S::CentroidPolygon { polygon } => need(*polygon, K::Polygon)?,
        S::CompassSegment { segment, center } => {
            need(*segment, K::Segment)?;
            need(*center, K::Point)?;
        }
        other => {
            for id in other.object_parents() {
                need(id, K::Point)?;
            }
        }
    }
    Ok(match def {
        S::Centroid { .. }
        | S::CentroidPolygon { .. }
        | S::Circumcenter { .. }
        | S::Incenter { .. } => K::Point,
        S::Median { .. } => K::Segment,
        S::Incircle { .. } | S::Compass { .. } | S::CompassSegment { .. } => K::Circle,
        S::Arc { .. } | S::ArcThrough { .. } | S::Semicircle { .. } => K::Arc,
        S::Sector { .. } | S::SectorThrough { .. } => K::Sector,
    })
}

pub(crate) fn evaluate(state: &State, def: &ShapeDef) -> Option<GeoValue> {
    use ShapeDef as S;
    let value = |id: &ObjectId| state.objects.get(id).map(|o| &o.value);
    let point = |id: &ObjectId| value(id)?.as_point();
    let triple = |ids: &[ObjectId; 3]| Some((point(&ids[0])?, point(&ids[1])?, point(&ids[2])?));
    let circle = |center, radius| GeoValue::Circle { center, radius };
    Some(match def {
        S::Centroid { points } => {
            let (a, b, c) = triple(points)?;
            GeoValue::Point((a + b + c) * (1.0 / 3.0))
        }
        S::CentroidPolygon { polygon } => {
            GeoValue::Point(polygon_centroid(value(polygon)?.as_polygon()?)?)
        }
        S::Median { points } => {
            let (a, b, c) = triple(points)?;
            GeoValue::Segment { start: a, end: b.midpoint(c) }
        }
        S::Circumcenter { points } => {
            let (a, b, c) = triple(points)?;
            GeoValue::Point(geom::circumcircle(a, b, c)?.0)
        }
        S::Incenter { points } => {
            let (a, b, c) = triple(points)?;
            GeoValue::Point(incircle(a, b, c)?.0)
        }
        S::Incircle { points } => {
            let (a, b, c) = triple(points)?;
            let (center, radius) = incircle(a, b, c)?;
            circle(center, radius)
        }
        S::Arc { points } | S::Sector { points } => {
            let (m, a, b) = triple(points)?;
            GeoValue::Arc(arc(m, a, b, matches!(def, S::Sector { .. }))?)
        }
        S::ArcThrough { points } | S::SectorThrough { points } => {
            let (a, b, c) = triple(points)?;
            GeoValue::Arc(arc_through(a, b, c, matches!(def, S::SectorThrough { .. }))?)
        }
        S::Semicircle { points: [a, b] } => {
            let (a, b) = (point(a)?, point(b)?);
            let center = a.midpoint(b);
            let half = arc(center, b, a, false)?;
            GeoValue::Arc(ArcValue { sweep: PI, ..half })
        }
        S::Compass { points } => {
            let (a, b, m) = triple(points)?;
            circle(m, a.distance(b))
        }
        S::CompassSegment { segment, center } => {
            let GeoValue::Segment { start, end } = value(segment)? else { return None };
            circle(point(center)?, start.distance(*end))
        }
    })
}

/// `Median(A, B, C)` med tre punkter er medianen i trekanten; ellers er det den statistiske.
pub(crate) fn declines(state: &State, name: &str, args: &[skolecas_expr::Expr]) -> bool {
    name == "Median"
        && !(args.len() == 3
            && args.iter().all(|a| match a {
                skolecas_expr::Expr::Symbol(s) => {
                    state.by_name(s).is_ok_and(|o| o.kind == ObjectKind::Point)
                }
                _ => false,
            }))
}

impl From<ShapeDef> for Definition {
    fn from(def: ShapeDef) -> Definition {
        Definition::Shape(def)
    }
}
