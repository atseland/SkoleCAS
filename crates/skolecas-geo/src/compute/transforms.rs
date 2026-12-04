//! Avbildningene: speiling, rotasjon, forstørring og parallellforskyvning. Resultatet har samme
//! type som objektet.

use super::{linear_of, need, need_point, number_of, point_of, radians, value_of};
use crate::construction::{GeoObject, State};
use crate::geom::Affine;
use crate::{GeoError, GeoValue, ObjectId, ObjectKind as K};

fn image(state: &State, object: ObjectId, map: &Affine) -> Option<GeoValue> {
    Some(value_of(state, object)?.transformed(map))
}

pub(super) fn reflect_kind(
    state: &State,
    object: ObjectId,
    mirror: ObjectId,
) -> Result<K, GeoError> {
    need(state, mirror, |k| k == K::Point || k.is_straight())?;
    need(state, object, K::is_transformable)
}

pub(super) fn reflect(state: &State, object: ObjectId, mirror: ObjectId) -> Option<GeoValue> {
    let map = match value_of(state, mirror)? {
        GeoValue::Point(p) => Affine::reflect_point(*p),
        other => {
            let l = other.as_linear()?;
            Affine::reflect_line(l.origin, l.dir)?
        }
    };
    image(state, object, &map)
}

/// Rotasjon og forstørring om et punkt.
pub(super) fn about_kind(state: &State, object: ObjectId, center: ObjectId) -> Result<K, GeoError> {
    need_point(state, center)?;
    need(state, object, K::is_transformable)
}

/// `object` rotert om `center` med vinkelen uttrykket til `of` gir.
pub(super) fn rotate(
    state: &State,
    of: &GeoObject,
    object: ObjectId,
    center: ObjectId,
) -> Option<GeoValue> {
    let turn = radians(state, number_of(state, of)?);
    image(state, object, &Affine::rotation(point_of(state, center)?, turn))
}

/// `object` forstørret om `center` med faktoren uttrykket til `of` gir.
pub(super) fn dilate(
    state: &State,
    of: &GeoObject,
    object: ObjectId,
    center: ObjectId,
) -> Option<GeoValue> {
    let map = Affine::dilation(point_of(state, center)?, number_of(state, of)?);
    image(state, object, &map)
}

pub(super) fn translate_kind(
    state: &State,
    object: ObjectId,
    vector: ObjectId,
) -> Result<K, GeoError> {
    need(state, vector, |k| k == K::Vector)?;
    need(state, object, K::is_transformable)
}

pub(super) fn translate(state: &State, object: ObjectId, vector: ObjectId) -> Option<GeoValue> {
    let v = linear_of(state, vector)?;
    image(state, object, &Affine::translation(v.dir))
}
