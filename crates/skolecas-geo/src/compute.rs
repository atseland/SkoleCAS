//! Typesjekk av definisjoner og utregning av verdier.

use std::f64::consts::{PI, TAU};

use skolecas_expr::{Expr, eval_f64};

use crate::construction::{GeoObject, State};
use crate::expression::{self, GeoEnv};
use crate::geom::{self, Affine, Linear, Point2};
use crate::{AngleArc, AngleValue, Definition, GeoError, GeoValue, Line, ObjectId, ObjectKind};

/// Statisk informasjon utledet av en definisjon.
pub(crate) struct Analysis {
    pub kind: ObjectKind,
    /// Alle objekter verdien avhenger av, uten duplikater.
    pub parents: Vec<ObjectId>,
    pub compiled: Option<Expr>,
}

/// Sjekk at definisjonen viser til objekter av riktig type.
pub(crate) fn analyze(state: &State, def: &Definition) -> Result<Analysis, GeoError> {
    use Definition as D;
    use ObjectKind as K;

    let kind_of = |id: ObjectId| state.get(id).map(|o| o.kind);
    let need = |id: ObjectId, ok: fn(K) -> bool| -> Result<K, GeoError> {
        let o = state.get(id)?;
        if ok(o.kind) {
            Ok(o.kind)
        } else {
            Err(GeoError::WrongType { name: o.name.clone(), found: o.kind })
        }
    };
    let point = |id| need(id, |k| k == K::Point);
    let points = |ids: &[ObjectId]| ids.iter().try_for_each(|id| point(*id).map(drop));
    let finite = |values: &[f64]| {
        if values.iter().all(|v| v.is_finite()) {
            Ok(())
        } else {
            Err(GeoError::InvalidDefinition("tallene må være endelige"))
        }
    };

    let kind = match def {
        D::FreePoint { x, y } => {
            finite(&[*x, *y])?;
            K::Point
        }
        D::PointOnObject { object, param } => {
            finite(&[*param])?;
            need(*object, K::is_path)?;
            K::Point
        }
        D::Intersection { a, b, index } => {
            let (ka, kb) = (need(*a, K::is_intersectable)?, need(*b, K::is_intersectable)?);
            if *index >= intersection_count(ka, kb) {
                return Err(GeoError::InvalidDefinition("ugyldig skjæringsnummer"));
            }
            K::Point
        }
        D::Midpoint { a, b } => {
            points(&[*a, *b])?;
            K::Point
        }
        D::Center { object } => {
            need(*object, |k| matches!(k, K::Segment | K::Circle))?;
            K::Point
        }
        D::PointAtDistance { from, angle, .. } => {
            finite(&[*angle])?;
            point(*from)?;
            K::Point
        }
        D::LineThrough { a, b } | D::PerpendicularBisector { a, b } => {
            points(&[*a, *b])?;
            K::Line
        }
        D::Segment { a, b } => {
            points(&[*a, *b])?;
            K::Segment
        }
        D::Ray { start, through } => {
            points(&[*start, *through])?;
            K::Ray
        }
        D::Vector { from, to } => {
            points(&[*from, *to])?;
            K::Vector
        }
        D::Parallel { line, point: p } | D::Perpendicular { line, point: p } => {
            need(*line, K::has_direction)?;
            point(*p)?;
            K::Line
        }
        D::SegmentBisector { segment } => {
            need(*segment, |k| matches!(k, K::Segment | K::Vector))?;
            K::Line
        }
        D::AngleBisector { a, vertex, c } => {
            points(&[*a, *vertex, *c])?;
            K::Line
        }
        D::CircleCenterPoint { center, through } => {
            points(&[*center, *through])?;
            K::Circle
        }
        D::CircleCenterRadius { center, .. } => {
            point(*center)?;
            K::Circle
        }
        D::CircleThreePoints { a, b, c } => {
            points(&[*a, *b, *c])?;
            K::Circle
        }
        D::Polygon { points: ids } => {
            if ids.len() < 3 {
                return Err(GeoError::InvalidDefinition("en mangekant trenger minst tre hjørner"));
            }
            points(ids)?;
            K::Polygon
        }
        D::RegularPolygon { a, b, n } => {
            if !(3..=360).contains(n) {
                return Err(GeoError::InvalidDefinition("antall hjørner må være fra 3 til 360"));
            }
            points(&[*a, *b])?;
            K::Polygon
        }
        D::PolygonVertex { polygon, .. } => {
            // Et hjørne utenfor mangekanten er bare udefinert; antallet kan endres ved omdefinering.
            need(*polygon, |k| k == K::Polygon)?;
            K::Point
        }
        D::Tangent { point: p, circle, index } => {
            if *index > 1 {
                return Err(GeoError::InvalidDefinition("ugyldig tangentnummer"));
            }
            point(*p)?;
            need(*circle, |k| k == K::Circle)?;
            K::Line
        }
        D::Reflect { object, mirror } => {
            need(*mirror, |k| k == K::Point || k.is_straight())?;
            need(*object, K::is_transformable)?
        }
        D::Rotate { object, center, .. } | D::Dilate { object, center, .. } => {
            point(*center)?;
            need(*object, K::is_transformable)?
        }
        D::Translate { object, vector } => {
            need(*vector, |k| k == K::Vector)?;
            need(*object, K::is_transformable)?
        }
        D::Distance { a, b } => {
            let (ka, kb) = (kind_of(*a)?, kind_of(*b)?);
            if ka == K::Point {
                need(*b, |k| k == K::Point || k.is_straight())?;
            } else {
                need(*a, K::is_straight)?;
                point(*b)?;
            }
            debug_assert!(ka == K::Point || kb == K::Point);
            K::Number
        }
        D::Angle { a, vertex, c } => {
            points(&[*a, *vertex, *c])?;
            K::Angle
        }
        D::Area { object } => {
            need(*object, |k| matches!(k, K::Polygon | K::Circle))?;
            K::Number
        }
        D::Slope { line } => {
            need(*line, K::has_direction)?;
            K::Number
        }
        D::Expression(expr) => {
            let c = expression::check(state, expr)?;
            return Ok(Analysis { kind: c.kind, parents: c.parents, compiled: Some(c.compiled) });
        }
    };

    let mut parents = def.object_parents();
    let mut compiled = None;
    if let Some(expr) = def.expr() {
        let c = expression::check_numeric(state, expr)?;
        parents.extend(c.parents);
        compiled = Some(c.compiled);
    }
    parents.sort_unstable();
    parents.dedup();
    Ok(Analysis { kind, parents, compiled })
}

/// Hvor mange skjæringspunkter to kurvetyper høyst kan ha.
pub(crate) fn intersection_count(a: ObjectKind, b: ObjectKind) -> usize {
    if a == ObjectKind::Circle || b == ObjectKind::Circle { 2 } else { 1 }
}

/// Skjæringspunkt nr. `index` mellom to kurver.
pub(crate) fn intersect(a: &GeoValue, b: &GeoValue, index: usize) -> Option<Point2> {
    let pick = |solutions: [Option<Point2>; 2]| solutions.get(index).copied().flatten();
    match (a.as_circle(), b.as_circle()) {
        (Some((c1, r1)), Some((c2, r2))) => pick(geom::circle_circle(c1, r1, c2, r2)),
        (Some((c, r)), None) => pick(geom::linear_circle(b.as_linear()?, c, r)),
        (None, Some((c, r))) => pick(geom::linear_circle(a.as_linear()?, c, r)),
        (None, None) if index == 0 => geom::linear_linear(a.as_linear()?, b.as_linear()?),
        _ => None,
    }
}

/// Målinger som både egne objekter og målefunksjoner i uttrykk bruker.
pub(crate) mod measure {
    use super::*;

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
            _ => None,
        }
    }

    pub fn perimeter(v: &GeoValue) -> Option<f64> {
        match v {
            GeoValue::Polygon(p) => Some(geom::perimeter(p)),
            GeoValue::Circle { radius, .. } => Some(TAU * radius),
            _ => None,
        }
    }

    pub fn length(v: &GeoValue) -> Option<f64> {
        match v {
            GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => {
                Some(start.distance(*end))
            }
            _ => None,
        }
    }

    /// `None` for loddrette linjer.
    pub fn slope(v: &GeoValue) -> Option<f64> {
        let d = v.as_linear()?.dir.unit()?;
        (d.x.abs() > geom::EPS * 1e-3).then(|| d.y / d.x)
    }
}

fn line(l: Option<Line>) -> Option<GeoValue> {
    l.map(GeoValue::Line)
}

fn bisector(a: Point2, b: Point2) -> Option<Line> {
    if a.coincides(b) {
        return None;
    }
    Line::new(a.midpoint(b), (b - a).perp())
}

fn regular_polygon(a: Point2, b: Point2, n: u32) -> Option<Vec<Point2>> {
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

/// Verdien til et objekt ut fra gjeldende verdier hos foreldrene.
pub(crate) fn evaluate(state: &State, object: &GeoObject) -> GeoValue {
    let all_defined =
        object.parents.iter().all(|p| state.objects.get(p).is_some_and(|o| o.value.is_defined()));
    if !all_defined {
        return GeoValue::Undefined;
    }
    try_evaluate(state, object).unwrap_or(GeoValue::Undefined).finite()
}

fn try_evaluate(state: &State, object: &GeoObject) -> Option<GeoValue> {
    use Definition as D;

    let value = |id: &ObjectId| state.objects.get(id).map(|o| &o.value);
    let point = |id: &ObjectId| value(id)?.as_point();
    let linear = |id: &ObjectId| -> Option<Linear> { value(id)?.as_linear() };
    let env = GeoEnv { state };
    let number = || -> Option<f64> {
        eval_f64(object.compiled.as_ref()?, &env).ok().filter(|v| v.is_finite())
    };

    Some(match &object.definition {
        D::FreePoint { x, y } => GeoValue::Point(Point2::new(*x, *y)),
        D::PointOnObject { object: carrier, param } => {
            GeoValue::Point(point_at(value(carrier)?, *param)?)
        }
        D::Intersection { a, b, index } => {
            GeoValue::Point(intersect(value(a)?, value(b)?, *index)?)
        }
        D::Midpoint { a, b } => GeoValue::Point(point(a)?.midpoint(point(b)?)),
        D::Center { object } => match value(object)? {
            GeoValue::Circle { center, .. } => GeoValue::Point(*center),
            GeoValue::Segment { start, end } => GeoValue::Point(start.midpoint(*end)),
            _ => return None,
        },
        D::PointAtDistance { from, angle, .. } => {
            GeoValue::Point(point(from)? + Point2::polar(*angle) * number()?)
        }
        D::LineThrough { a, b } => line(Line::through(point(a)?, point(b)?))?,
        D::Segment { a, b } => GeoValue::Segment { start: point(a)?, end: point(b)? },
        D::Ray { start, through } => {
            let (s, t) = (point(start)?, point(through)?);
            if s.coincides(t) {
                return None;
            }
            GeoValue::Ray { origin: s, dir: t - s }
        }
        D::Vector { from, to } => GeoValue::Vector { start: point(from)?, end: point(to)? },
        D::Parallel { line: l, point: p } => line(Line::new(point(p)?, linear(l)?.dir.unit()?))?,
        D::Perpendicular { line: l, point: p } => {
            line(Line::new(point(p)?, linear(l)?.dir.unit()?.perp()))?
        }
        D::PerpendicularBisector { a, b } => line(bisector(point(a)?, point(b)?))?,
        D::SegmentBisector { segment } => {
            let s = linear(segment)?;
            line(bisector(s.at(0.0), s.at(1.0)))?
        }
        D::AngleBisector { a, vertex, c } => {
            let v = point(vertex)?;
            let angle = measure::angle(point(a)?, v, point(c)?)?;
            let start = angle.arc?.start;
            line(Line::new(v, Point2::polar(start + angle.radians / 2.0)))?
        }
        D::CircleCenterPoint { center, through } => {
            let c = point(center)?;
            GeoValue::Circle { center: c, radius: c.distance(point(through)?) }
        }
        D::CircleCenterRadius { center, .. } => {
            let radius = number().filter(|r| *r >= 0.0)?;
            GeoValue::Circle { center: point(center)?, radius }
        }
        D::CircleThreePoints { a, b, c } => {
            let (center, radius) = geom::circumcircle(point(a)?, point(b)?, point(c)?)?;
            GeoValue::Circle { center, radius }
        }
        D::Polygon { points } => {
            GeoValue::Polygon(points.iter().map(point).collect::<Option<_>>()?)
        }
        D::RegularPolygon { a, b, n } => {
            GeoValue::Polygon(regular_polygon(point(a)?, point(b)?, *n)?)
        }
        D::PolygonVertex { polygon, index } => {
            GeoValue::Point(*value(polygon)?.as_polygon()?.get(*index)?)
        }
        D::Tangent { point: p, circle, index } => {
            let (center, radius) = value(circle)?.as_circle()?;
            let from = point(p)?;
            let (_, dir) = geom::tangent(from, center, radius, *index)?;
            line(Line::new(from, dir))?
        }
        D::Reflect { object, mirror } => {
            let map = match value(mirror)? {
                GeoValue::Point(p) => Affine::reflect_point(*p),
                other => {
                    let l = other.as_linear()?;
                    Affine::reflect_line(l.origin, l.dir)?
                }
            };
            value(object)?.transformed(&map)
        }
        D::Rotate { object, center, .. } => {
            value(object)?.transformed(&Affine::rotation(point(center)?, number()?))
        }
        D::Dilate { object, center, .. } => {
            value(object)?.transformed(&Affine::dilation(point(center)?, number()?))
        }
        D::Translate { object, vector } => {
            let v = linear(vector)?;
            value(object)?.transformed(&Affine::translation(v.dir))
        }
        D::Distance { a, b } => GeoValue::Number(measure::distance(value(a)?, value(b)?)?),
        D::Angle { a, vertex, c } => {
            GeoValue::Angle(measure::angle(point(a)?, point(vertex)?, point(c)?)?)
        }
        D::Area { object } => GeoValue::Number(measure::area(value(object)?)?),
        D::Slope { line } => GeoValue::Number(measure::slope(value(line)?)?),
        D::Expression(_) => match object.compiled.as_ref()? {
            Expr::Assign { .. } => GeoValue::Function,
            Expr::Tuple(items) => {
                let coordinate = |i: usize| eval_f64(items.get(i)?, &env).ok();
                GeoValue::Point(Point2::new(coordinate(0)?, coordinate(1)?))
            }
            _ if object.kind == ObjectKind::Angle => {
                GeoValue::Angle(AngleValue { radians: number()?, arc: None })
            }
            _ => GeoValue::Number(number()?),
        },
    })
}

/// Punktet med gitt parameter på en bærer.
pub(crate) fn point_at(carrier: &GeoValue, param: f64) -> Option<Point2> {
    match carrier {
        GeoValue::Circle { center, radius } => Some(*center + Point2::polar(param) * *radius),
        GeoValue::Polygon(points) => geom::polygon_at(points, param),
        other => {
            let l = other.as_linear()?;
            Some(l.at(param.clamp(l.min, l.max)))
        }
    }
}

/// Parameteren til punktet på bæreren nærmest `p`.
pub(crate) fn project(carrier: &GeoValue, p: Point2) -> Option<f64> {
    match carrier {
        GeoValue::Circle { center, .. } => Some((p - *center).angle()),
        GeoValue::Polygon(points) => Some(geom::polygon_project(points, p)),
        other => other.as_linear().map(|l| l.project(p)),
    }
}
