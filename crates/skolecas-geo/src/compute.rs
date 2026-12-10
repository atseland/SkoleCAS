//! Typesjekk av definisjoner og utregning av verdier.
//!
//! De to uttømmende `match`-ene her sender hver definisjon til familien den hører til; der står
//! sjekken og utregningen sammen.

use skolecas_expr::msg;

use skolecas_expr::eval_f64;

use crate::conic;
use crate::construction::{GeoObject, State};
use crate::expression::{self as expressions, GeoEnv};
use crate::geom::{Linear, Point2};
use crate::vectors;
use crate::{Definition, GeoError, GeoValue, ObjectId, ObjectKind};

mod curves;
mod expression;
mod figures;
mod graphs;
mod lines;
pub(crate) mod measure;
mod points;
mod transforms;

pub(crate) use curves::{intersect, intersection_count, point_at, project, total};

/// Statisk informasjon utledet av en definisjon.
pub(crate) struct Analysis {
    pub kind: ObjectKind,
    /// Alle objekter verdien avhenger av, uten duplikater.
    pub parents: Vec<ObjectId>,
}

/// Typen til objektet `id`, når den består sjekken `ok`.
fn need(state: &State, id: ObjectId, ok: fn(ObjectKind) -> bool) -> Result<ObjectKind, GeoError> {
    let o = state.get(id)?;
    if ok(o.kind) {
        Ok(o.kind)
    } else {
        Err(GeoError::WrongType { name: o.name.clone(), found: o.kind })
    }
}

fn need_point(state: &State, id: ObjectId) -> Result<(), GeoError> {
    need(state, id, |k| k == ObjectKind::Point).map(drop)
}

fn need_points(state: &State, ids: &[ObjectId]) -> Result<(), GeoError> {
    ids.iter().try_for_each(|id| need_point(state, *id))
}

fn finite(values: &[f64]) -> Result<(), GeoError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(GeoError::InvalidDefinition(msg!("geo.finite")))
    }
}

fn value_of(state: &State, id: ObjectId) -> Option<&GeoValue> {
    state.objects.get(&id).map(|o| &o.value)
}

fn point_of(state: &State, id: ObjectId) -> Option<Point2> {
    value_of(state, id)?.as_point()
}

fn linear_of(state: &State, id: ObjectId) -> Option<Linear> {
    value_of(state, id)?.as_linear()
}

/// Tallet uttrykket i definisjonen til `object` gir (en lengde, radius, vinkel eller faktor).
fn number_of(state: &State, object: &GeoObject) -> Option<f64> {
    let expr = vectors::scalar(state, object.definition.expr()?);
    eval_f64(&expr, &GeoEnv::new(state)).ok().filter(|v| v.is_finite())
}

/// En vinkel slik evaluatoren gir den, i radianer.
fn radians(state: &State, angle: f64) -> f64 {
    if state.degrees { angle.to_radians() } else { angle }
}

/// Sjekk at definisjonen viser til objekter av riktig type.
pub(crate) fn analyze(state: &State, def: &Definition) -> Result<Analysis, GeoError> {
    use Definition as D;
    use ObjectKind as K;

    let kind = match def {
        // Et tallpar skrevet rett ut er blitt et fritt punkt; i rommet mangler det z.
        D::FreePoint { x, y } if state.dimension == crate::Dimension::Space => {
            use skolecas_expr::Expr;
            let at = crate::construction::literal;
            let fixed = Expr::Tuple(vec![at(*x)?, at(*y)?, Expr::int(0)]);
            return Err(crate::space::plane_point(&fixed));
        }
        D::FreePoint { x, y } => points::free_kind(*x, *y)?,
        D::PointOnObject { object, param } => points::on_object_kind(state, *object, *param)?,
        D::Intersection { a, b, index } => points::intersection_kind(state, *a, *b, *index)?,
        D::Midpoint { a, b } => points::midpoint_kind(state, *a, *b)?,
        D::Center { object } => points::center_kind(state, *object)?,
        D::PointAtDistance { from, angle, .. } => points::at_distance_kind(state, *from, *angle)?,
        D::LineThrough { a, b } | D::PerpendicularBisector { a, b } => {
            lines::between_kind(state, *a, *b, K::Line)?
        }
        D::Segment { a, b } => lines::between_kind(state, *a, *b, K::Segment)?,
        D::Ray { start, through } => lines::between_kind(state, *start, *through, K::Ray)?,
        D::Vector { from, to } => lines::between_kind(state, *from, *to, K::Vector)?,
        D::Parallel { line, point } | D::Perpendicular { line, point } => {
            lines::beside_kind(state, *line, *point)?
        }
        D::SegmentBisector { segment } => lines::segment_bisector_kind(state, *segment)?,
        D::AngleBisector { a, vertex, c } => lines::angle_bisector_kind(state, [*a, *vertex, *c])?,
        D::LineBisector { a, b, index } => lines::line_bisector_kind(state, *a, *b, *index)?,
        D::Tangent { point, circle, index } => lines::tangent_kind(state, *point, *circle, *index)?,
        D::CircleCenterPoint { center, through } => {
            figures::center_point_kind(state, *center, *through)?
        }
        D::CircleCenterRadius { center, .. } => figures::center_radius_kind(state, *center)?,
        D::CircleThreePoints { a, b, c } => figures::three_points_kind(state, [*a, *b, *c])?,
        D::Polygon { points } => figures::polygon_kind(state, points)?,
        D::RegularPolygon { a, b, n } => figures::regular_kind(state, *a, *b, *n)?,
        D::PolygonVertex { polygon, .. } => figures::vertex_kind(state, *polygon)?,
        D::Reflect { object, mirror } => transforms::reflect_kind(state, *object, *mirror)?,
        D::Rotate { object, center, .. } | D::Dilate { object, center, .. } => {
            transforms::about_kind(state, *object, *center)?
        }
        D::Translate { object, vector } => transforms::translate_kind(state, *object, *vector)?,
        D::Distance { a, b } => measure::distance_kind(state, *a, *b)?,
        D::Angle { a, vertex, c } => measure::angle_kind(state, [*a, *vertex, *c])?,
        D::Area { object } => measure::area_kind(state, *object)?,
        D::Slope { line } => measure::slope_kind(state, *line)?,
        D::Root { object, from, to, .. } | D::Extremum { object, from, to, .. } => {
            graphs::searched_kind(state, *object, *from, *to)?
        }
        D::YIntercept { object } => graphs::y_intercept_kind(state, *object)?,
        D::GraphIntersection { a, b, from, to, .. } => {
            graphs::intersection_kind(state, *a, *b, *from, *to)?
        }
        D::Conic(def) => conic::analyze(state, def)?,
        // Kladden gir både typen og foreldrene.
        D::Inline(def) => {
            let c = crate::inline::check(state, def)?;
            return Ok(Analysis { kind: c.kind, parents: c.parents });
        }
        D::Expression(expr) => {
            let c = expressions::check(state, expr)?;
            return Ok(Analysis { kind: c.kind, parents: c.parents });
        }
        D::Locus { point, driver } => {
            crate::locus::analyze(state, *point, *driver)?;
            K::Locus
        }
        D::Shape(def) => crate::shapes::analyze(state, def)?,
    };

    let mut parents = def.object_parents();
    if let Some(expr) = def.expr() {
        parents.extend(expressions::check_numeric(state, expr)?.parents);
    }
    parents.sort_unstable();
    parents.dedup();
    Ok(Analysis { kind, parents })
}

/// Verdien til et objekt ut fra gjeldende verdier hos foreldrene.
pub(crate) fn evaluate(state: &State, object: &GeoObject) -> GeoValue {
    let all_defined =
        object.parents.iter().all(|p| state.objects.get(p).is_some_and(|o| o.value.is_defined()));
    // En tekst vises selv om en verdi i den er udefinert.
    if !all_defined && object.kind != ObjectKind::Text {
        return GeoValue::Undefined;
    }
    try_evaluate(state, object).unwrap_or(GeoValue::Undefined).finite()
}

fn try_evaluate(state: &State, object: &GeoObject) -> Option<GeoValue> {
    use Definition as D;

    match &object.definition {
        D::FreePoint { x, y } => points::free(*x, *y),
        D::PointOnObject { object: carrier, param } => points::on_object(state, *carrier, *param),
        D::Intersection { a, b, index } => points::intersection(state, *a, *b, *index),
        D::Midpoint { a, b } => points::midpoint(state, *a, *b),
        D::Center { object } => points::center(state, *object),
        D::PointAtDistance { from, angle, .. } => points::at_distance(state, object, *from, *angle),
        D::LineThrough { a, b } => lines::through(state, *a, *b),
        D::Segment { a, b } => lines::segment(state, *a, *b),
        D::Ray { start, through } => lines::ray(state, *start, *through),
        D::Vector { from, to } => lines::vector(state, *from, *to),
        D::Parallel { line, point } => lines::parallel(state, *line, *point),
        D::Perpendicular { line, point } => lines::perpendicular(state, *line, *point),
        D::PerpendicularBisector { a, b } => lines::perpendicular_bisector(state, *a, *b),
        D::SegmentBisector { segment } => lines::segment_bisector(state, *segment),
        D::AngleBisector { a, vertex, c } => lines::angle_bisector(state, [*a, *vertex, *c]),
        D::LineBisector { a, b, index } => lines::line_bisector(state, *a, *b, *index),
        D::Tangent { point, circle, index } => lines::tangent(state, *point, *circle, *index),
        D::CircleCenterPoint { center, through } => figures::center_point(state, *center, *through),
        D::CircleCenterRadius { center, .. } => figures::center_radius(state, object, *center),
        D::CircleThreePoints { a, b, c } => figures::three_points(state, [*a, *b, *c]),
        D::Polygon { points } => figures::polygon(state, points),
        D::RegularPolygon { a, b, n } => figures::regular(state, *a, *b, *n),
        D::PolygonVertex { polygon, index } => figures::vertex(state, *polygon, *index),
        D::Reflect { object, mirror } => transforms::reflect(state, *object, *mirror),
        D::Rotate { object: of, center, .. } => transforms::rotate(state, object, *of, *center),
        D::Dilate { object: of, center, .. } => transforms::dilate(state, object, *of, *center),
        D::Translate { object, vector } => transforms::translate(state, *object, *vector),
        D::Distance { a, b } => measure::distance_value(state, *a, *b),
        D::Angle { a, vertex, c } => measure::angle_value(state, [*a, *vertex, *c]),
        D::Area { object } => measure::area_value(state, *object),
        D::Slope { line } => measure::slope_value(state, *line),
        D::Root { object, index, from, to } => graphs::root(state, *object, *index, *from, *to),
        D::Extremum { object, index, from, to } => {
            graphs::extremum(state, *object, *index, *from, *to)
        }
        D::YIntercept { object } => graphs::y_intercept(state, *object),
        D::GraphIntersection { a, b, index, from, to } => {
            graphs::intersection(state, [*a, *b], *index, *from, *to)
        }
        D::Expression(_) if object.kind.is_space() => {
            let expr = object.effective_expr()?;
            Some(GeoValue::Space(crate::space::evaluate(state, object.kind, expr)?))
        }
        D::Expression(_) => {
            expression::value(object.kind, object.effective_expr()?, &GeoEnv::new(state))
        }
        D::Conic(def) => conic::evaluate(state, def),
        D::Inline(def) => crate::inline::evaluate(state, def),
        // Regnes ut i [`evaluate`].
        D::Locus { .. } => None,
        D::Shape(def) => crate::shapes::evaluate(state, def),
    }
}
