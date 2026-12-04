//! Målinger: funksjonene egne objekter og målefunksjoner i uttrykk deler, og definisjonene som
//! er målinger.

use std::f64::consts::{PI, TAU};

use super::{need, need_point, need_points, point_of, value_of};
use crate::construction::State;
use crate::geom::{self, Point2};
use crate::{AngleArc, AngleValue, GeoError, GeoValue, ObjectId, ObjectKind as K};

pub fn distance(a: &GeoValue, b: &GeoValue) -> Option<f64> {
    match (a, b) {
        (GeoValue::Point(p), other) => other.distance_to(*p),
        (other, GeoValue::Point(p)) => other.distance_to(*p),
        _ => None,
    }
}

pub fn angle(a: Point2, vertex: Point2, c: Point2) -> Option<AngleValue> {
    if a.coincides(vertex) || c.coincides(vertex) {
        return None;
    }
    Some(AngleValue {
        radians: geom::ccw_angle(a - vertex, c - vertex),
        arc: Some(AngleArc { vertex, start: (a - vertex).angle() }),
    })
}

pub fn area(v: &GeoValue) -> Option<f64> {
    match v {
        GeoValue::Polygon(p) => Some(geom::signed_area(p).abs()),
        GeoValue::Circle { radius, .. } => Some(PI * radius * radius),
        GeoValue::Arc(a) if a.sector => Some(a.area()),
        GeoValue::Conic(c) => c.area(),
        _ => None,
    }
}

pub fn perimeter(v: &GeoValue) -> Option<f64> {
    match v {
        GeoValue::Polygon(p) => Some(geom::perimeter(p)),
        GeoValue::Circle { radius, .. } => Some(TAU * radius),
        GeoValue::Arc(a) => Some(a.perimeter()),
        _ => None,
    }
}

pub fn length(v: &GeoValue) -> Option<f64> {
    match v {
        GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => {
            Some(start.distance(*end))
        }
        GeoValue::Arc(a) => Some(a.length()),
        _ => None,
    }
}

/// `None` for loddrette linjer.
pub fn slope(v: &GeoValue) -> Option<f64> {
    let d = v.as_linear()?.dir.unit()?;
    (d.x.abs() > geom::EPS * 1e-3).then(|| d.y / d.x)
}

pub(super) fn distance_kind(state: &State, a: ObjectId, b: ObjectId) -> Result<K, GeoError> {
    let (ka, kb) = (state.get(a)?.kind, state.get(b)?.kind);
    if ka == K::Point {
        need(state, b, |k| k == K::Point || k.is_straight())?;
    } else {
        need(state, a, K::is_straight)?;
        need_point(state, b)?;
    }
    debug_assert!(ka == K::Point || kb == K::Point);
    Ok(K::Number)
}

pub(super) fn distance_value(state: &State, a: ObjectId, b: ObjectId) -> Option<GeoValue> {
    Some(GeoValue::Number(distance(value_of(state, a)?, value_of(state, b)?)?))
}

pub(super) fn angle_kind(state: &State, corners: [ObjectId; 3]) -> Result<K, GeoError> {
    need_points(state, &corners)?;
    Ok(K::Angle)
}

pub(super) fn angle_value(state: &State, [a, vertex, c]: [ObjectId; 3]) -> Option<GeoValue> {
    let (a, vertex, c) = (point_of(state, a)?, point_of(state, vertex)?, point_of(state, c)?);
    Some(GeoValue::Angle(angle(a, vertex, c)?))
}

pub(super) fn area_kind(state: &State, object: ObjectId) -> Result<K, GeoError> {
    need(state, object, |k| matches!(k, K::Polygon | K::Circle | K::Conic | K::Sector))?;
    Ok(K::Number)
}

pub(super) fn area_value(state: &State, object: ObjectId) -> Option<GeoValue> {
    Some(GeoValue::Number(area(value_of(state, object)?)?))
}

pub(super) fn slope_kind(state: &State, line: ObjectId) -> Result<K, GeoError> {
    need(state, line, K::has_direction)?;
    Ok(K::Number)
}

pub(super) fn slope_value(state: &State, line: ObjectId) -> Option<GeoValue> {
    Some(GeoValue::Number(slope(value_of(state, line)?)?))
}
