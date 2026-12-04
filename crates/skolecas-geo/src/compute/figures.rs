//! Sirkler og mangekanter.

use skolecas_expr::msg;
use std::f64::consts::TAU;

use super::{need, need_point, need_points, number_of, point_of, value_of};
use crate::construction::{GeoObject, State};
use crate::geom::{self, Affine, Point2};
use crate::{GeoError, GeoValue, ObjectId, ObjectKind as K};

pub(super) fn center_point_kind(
    state: &State,
    center: ObjectId,
    through: ObjectId,
) -> Result<K, GeoError> {
    need_points(state, &[center, through])?;
    Ok(K::Circle)
}

pub(super) fn center_point(state: &State, center: ObjectId, through: ObjectId) -> Option<GeoValue> {
    let c = point_of(state, center)?;
    Some(GeoValue::Circle { center: c, radius: c.distance(point_of(state, through)?) })
}

pub(super) fn center_radius_kind(state: &State, center: ObjectId) -> Result<K, GeoError> {
    need_point(state, center)?;
    Ok(K::Circle)
}

/// Sirkelen med radien uttrykket til `object` gir.
pub(super) fn center_radius(
    state: &State,
    object: &GeoObject,
    center: ObjectId,
) -> Option<GeoValue> {
    let radius = number_of(state, object).filter(|r| *r >= 0.0)?;
    Some(GeoValue::Circle { center: point_of(state, center)?, radius })
}

pub(super) fn three_points_kind(state: &State, corners: [ObjectId; 3]) -> Result<K, GeoError> {
    need_points(state, &corners)?;
    Ok(K::Circle)
}

pub(super) fn three_points(state: &State, [a, b, c]: [ObjectId; 3]) -> Option<GeoValue> {
    let (center, radius) =
        geom::circumcircle(point_of(state, a)?, point_of(state, b)?, point_of(state, c)?)?;
    Some(GeoValue::Circle { center, radius })
}

pub(super) fn polygon_kind(state: &State, corners: &[ObjectId]) -> Result<K, GeoError> {
    if corners.len() < 3 {
        return Err(GeoError::InvalidDefinition(msg!("geo.polygonCorners")));
    }
    need_points(state, corners)?;
    Ok(K::Polygon)
}

pub(super) fn polygon(state: &State, corners: &[ObjectId]) -> Option<GeoValue> {
    Some(GeoValue::Polygon(corners.iter().map(|p| point_of(state, *p)).collect::<Option<_>>()?))
}

pub(super) fn regular_kind(state: &State, a: ObjectId, b: ObjectId, n: u32) -> Result<K, GeoError> {
    if !(3..=360).contains(&n) {
        return Err(GeoError::InvalidDefinition(msg!("geo.cornerCount")));
    }
    need_points(state, &[a, b])?;
    Ok(K::Polygon)
}

fn regular_corners(a: Point2, b: Point2, n: u32) -> Option<Vec<Point2>> {
    if a.coincides(b) {
        return None;
    }
    let turn = TAU / f64::from(n);
    let side = b - a;
    let mut points = vec![a, b];
    let mut last = b;
    for k in 1..n - 1 {
        let step = Affine::rotation(Point2::new(0.0, 0.0), turn * f64::from(k)).vector(side);
        last = last + step;
        points.push(last);
    }
    Some(points)
}

pub(super) fn regular(state: &State, a: ObjectId, b: ObjectId, n: u32) -> Option<GeoValue> {
    Some(GeoValue::Polygon(regular_corners(point_of(state, a)?, point_of(state, b)?, n)?))
}

pub(super) fn vertex_kind(state: &State, polygon: ObjectId) -> Result<K, GeoError> {
    // Et hjørne utenfor mangekanten er bare udefinert; antallet kan endres ved omdefinering.
    need(state, polygon, |k| k == K::Polygon)?;
    Ok(K::Point)
}

pub(super) fn vertex(state: &State, polygon: ObjectId, index: usize) -> Option<GeoValue> {
    Some(GeoValue::Point(*value_of(state, polygon)?.as_polygon()?.get(index)?))
}
