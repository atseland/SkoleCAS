//! Punkter: frie, bundne til en bærer, skjæringer, midtpunkter og punkter på gitt avstand.

use skolecas_expr::msg;

use super::{curves, finite, need, need_point, need_points, point_of, value_of};
use crate::construction::{GeoObject, State};
use crate::geom::Point2;
use crate::graph;
use crate::{GeoError, GeoValue, ObjectId, ObjectKind as K};

pub(super) fn free_kind(x: f64, y: f64) -> Result<K, GeoError> {
    finite(&[x, y])?;
    Ok(K::Point)
}

pub(super) fn free(x: f64, y: f64) -> Option<GeoValue> {
    Some(GeoValue::Point(Point2::new(x, y)))
}

pub(super) fn on_object_kind(state: &State, carrier: ObjectId, param: f64) -> Result<K, GeoError> {
    finite(&[param])?;
    need(state, carrier, K::is_path)?;
    Ok(K::Point)
}

pub(super) fn on_object(state: &State, carrier: ObjectId, param: f64) -> Option<GeoValue> {
    Some(GeoValue::Point(curves::point_at(value_of(state, carrier)?, param)?))
}

pub(super) fn intersection_kind(
    state: &State,
    a: ObjectId,
    b: ObjectId,
    index: usize,
) -> Result<K, GeoError> {
    // Med en graf på den ene siden er det den andre feilen gjelder.
    for id in [a, b] {
        if !graph::meets_graphs(state.get(id)?) {
            need(state, id, K::is_intersectable)?;
        }
    }
    let ka = need(state, a, K::is_intersectable)?;
    let kb = need(state, b, K::is_intersectable)?;
    if index >= curves::intersection_count(ka, kb) {
        return Err(GeoError::InvalidDefinition(msg!("geo.intersectionNumber")));
    }
    Ok(K::Point)
}

pub(super) fn intersection(
    state: &State,
    a: ObjectId,
    b: ObjectId,
    index: usize,
) -> Option<GeoValue> {
    Some(GeoValue::Point(curves::intersect(value_of(state, a)?, value_of(state, b)?, index)?))
}

pub(super) fn midpoint_kind(state: &State, a: ObjectId, b: ObjectId) -> Result<K, GeoError> {
    need_points(state, &[a, b])?;
    Ok(K::Point)
}

pub(super) fn midpoint(state: &State, a: ObjectId, b: ObjectId) -> Option<GeoValue> {
    Some(GeoValue::Point(point_of(state, a)?.midpoint(point_of(state, b)?)))
}

pub(super) fn center_kind(state: &State, object: ObjectId) -> Result<K, GeoError> {
    need(state, object, |k| matches!(k, K::Segment | K::Circle | K::Conic | K::Arc | K::Sector))?;
    Ok(K::Point)
}

pub(super) fn center(state: &State, object: ObjectId) -> Option<GeoValue> {
    Some(GeoValue::Point(match value_of(state, object)? {
        GeoValue::Circle { center, .. } => *center,
        GeoValue::Segment { start, end } => start.midpoint(*end),
        GeoValue::Arc(a) => a.center,
        GeoValue::Conic(c) => c.center()?,
        _ => return None,
    }))
}

pub(super) fn at_distance_kind(state: &State, from: ObjectId, angle: f64) -> Result<K, GeoError> {
    finite(&[angle])?;
    need_point(state, from)?;
    Ok(K::Point)
}

/// Punktet i avstanden uttrykket til `object` gir, i retningen `angle` fra `from`.
pub(super) fn at_distance(
    state: &State,
    object: &GeoObject,
    from: ObjectId,
    angle: f64,
) -> Option<GeoValue> {
    let length = super::number_of(state, object)?;
    Some(GeoValue::Point(point_of(state, from)? + Point2::polar(angle) * length))
}
