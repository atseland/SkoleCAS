//! Typesjekk av definisjoner og utregning av verdier.

use skolecas_expr::msg;
use std::f64::consts::{PI, TAU};

use skolecas_expr::{Expr, eval_f64};

// --- conic ---
use crate::conic;
use crate::construction::{GeoObject, State};
use crate::expression::{self, GeoEnv};
use crate::geom::{self, Affine, Linear, Point2};
use crate::graph;
use crate::polynomial;
// --- lists ---
use crate::{lists, vectors};
// --- /lists ---
use crate::{AngleArc, AngleValue, Definition, GeoError, GeoValue, Line, ObjectId, ObjectKind};

/// Statisk informasjon utledet av en definisjon.
pub(crate) struct Analysis {
    pub kind: ObjectKind,
    /// Alle objekter verdien avhenger av, uten duplikater.
    pub parents: Vec<ObjectId>,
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
    let curve_graph = |id: ObjectId| -> Result<(), GeoError> {
        let o = state.get(id)?;
        if graph::is_graph(o) {
            Ok(())
        } else {
            Err(GeoError::WrongType { name: o.name.clone(), found: o.kind })
        }
    };
    let interval = |from: f64, to: f64| {
        // Hele tallinja, eller et valgt, endelig intervall.
        if crate::search::is_whole(from, to) || from.is_finite() && to.is_finite() && from < to {
            Ok(())
        } else {
            Err(GeoError::InvalidDefinition(msg!("geo.intervalOrder")))
        }
    };
    let finite = |values: &[f64]| {
        if values.iter().all(|v| v.is_finite()) {
            Ok(())
        } else {
            Err(GeoError::InvalidDefinition(msg!("geo.finite")))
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
            // Med en graf på den ene siden er det den andre feilen gjelder.
            for id in [*a, *b] {
                if !graph::meets_graphs(state.get(id)?) {
                    need(id, K::is_intersectable)?;
                }
            }
            let (ka, kb) = (need(*a, K::is_intersectable)?, need(*b, K::is_intersectable)?);
            if *index >= intersection_count(ka, kb) {
                return Err(GeoError::InvalidDefinition(msg!("geo.intersectionNumber")));
            }
            K::Point
        }
        D::Midpoint { a, b } => {
            points(&[*a, *b])?;
            K::Point
        }
        D::Center { object } => {
            need(*object, |k| matches!(k, K::Segment | K::Circle | K::Conic | K::Arc | K::Sector))?;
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
                return Err(GeoError::InvalidDefinition(msg!("geo.polygonCorners")));
            }
            points(ids)?;
            K::Polygon
        }
        D::RegularPolygon { a, b, n } => {
            if !(3..=360).contains(n) {
                return Err(GeoError::InvalidDefinition(msg!("geo.cornerCount")));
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
                return Err(GeoError::InvalidDefinition(msg!("geo.tangentNumber")));
            }
            point(*p)?;
            need(*circle, |k| matches!(k, K::Circle | K::Conic))?;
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
            need(*object, |k| matches!(k, K::Polygon | K::Circle | K::Conic | K::Sector))?;
            K::Number
        }
        D::Slope { line } => {
            need(*line, K::has_direction)?;
            K::Number
        }
        D::LineBisector { a, b, index } => {
            if *index > 1 {
                return Err(GeoError::InvalidDefinition(msg!("geo.bisectorNumber")));
            }
            need(*a, K::has_direction)?;
            need(*b, K::has_direction)?;
            K::Line
        }
        D::Root { object, from, to, .. } | D::Extremum { object, from, to, .. } => {
            curve_graph(*object)?;
            interval(*from, *to)?;
            K::Point
        }
        D::YIntercept { object } => {
            curve_graph(*object)?;
            K::Point
        }
        D::GraphIntersection { a, b, from, to, .. } => {
            curve_graph(*a)?;
            if !state.get(*b).is_ok_and(graph::is_graph) {
                need(*b, K::is_intersectable)?;
            }
            interval(*from, *to)?;
            K::Point
        }
        // --- conic ---
        D::Conic(def) => conic::analyze(state, def)?,
        // --- inline --- kladden gir både typen og foreldrene.
        D::Inline(def) => {
            let c = crate::inline::check(state, def)?;
            return Ok(Analysis { kind: c.kind, parents: c.parents });
        }
        D::Expression(expr) => {
            let c = expression::check(state, expr)?;
            return Ok(Analysis { kind: c.kind, parents: c.parents });
        }
        // --- locus ---
        D::Locus { point, driver } => {
            crate::locus::analyze(state, *point, *driver)?;
            K::Locus
        }
        // --- dynamics ---
        D::Shape(def) => crate::shapes::analyze(state, def)?,
    };

    let mut parents = def.object_parents();
    if let Some(expr) = def.expr() {
        parents.extend(expression::check_numeric(state, expr)?.parents);
    }
    parents.sort_unstable();
    parents.dedup();
    Ok(Analysis { kind, parents })
}

/// Hvor mange skjæringspunkter to kurvetyper høyst kan ha.
pub(crate) fn intersection_count(a: ObjectKind, b: ObjectKind) -> usize {
    // --- conic --- en rett kurve møter et kjeglesnitt i to punkter, to krumme i fire.
    if a == ObjectKind::Conic || b == ObjectKind::Conic {
        return if a.is_straight() || b.is_straight() { 2 } else { 4 };
    }
    let round = |k| matches!(k, ObjectKind::Circle | ObjectKind::Arc);
    if round(a) || round(b) { 2 } else { 1 }
}

// --- conic ---
/// Skjæringspunkt nr. `index` der minst én av kurvene er et kjeglesnitt.
fn intersect_conic(a: &GeoValue, b: &GeoValue, index: usize) -> Option<Point2> {
    let curve = |v: &GeoValue| match v {
        GeoValue::Conic(c) => Some(c.clone()),
        GeoValue::Circle { center, radius } => crate::Conic::circle(*center, *radius),
        _ => None,
    };
    match (curve(a), curve(b)) {
        (Some(p), Some(q)) => conic::intersect_all(&p, &q).get(index).copied(),
        (Some(c), None) => conic::linear_conic(b.as_linear()?, &c).get(index).copied().flatten(),
        (None, Some(c)) => conic::linear_conic(a.as_linear()?, &c).get(index).copied().flatten(),
        (None, None) => None,
    }
}
// --- /conic ---

/// Skjæringspunkt nr. `index` mellom to kurver.
pub(crate) fn intersect(a: &GeoValue, b: &GeoValue, index: usize) -> Option<Point2> {
    // --- dynamics --- en bue skjærer som sirkelen sin, der punktet ligger på buen.
    if let GeoValue::Arc(arc) = a {
        let circle = GeoValue::Circle { center: arc.center, radius: arc.radius };
        return intersect(&circle, b, index).filter(|p| arc.spans(*p));
    }
    if let GeoValue::Arc(arc) = b {
        let circle = GeoValue::Circle { center: arc.center, radius: arc.radius };
        return intersect(a, &circle, index).filter(|p| arc.spans(*p));
    }
    // --- conic ---
    if matches!(a, GeoValue::Conic(_)) || matches!(b, GeoValue::Conic(_)) {
        return intersect_conic(a, b, index);
    }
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
            // --- dynamics ---
            GeoValue::Arc(a) if a.sector => Some(a.area()),
            // --- conic ---
            GeoValue::Conic(c) => c.area(),
            _ => None,
        }
    }

    pub fn perimeter(v: &GeoValue) -> Option<f64> {
        match v {
            GeoValue::Polygon(p) => Some(geom::perimeter(p)),
            GeoValue::Circle { radius, .. } => Some(TAU * radius),
            // --- dynamics ---
            GeoValue::Arc(a) => Some(a.perimeter()),
            _ => None,
        }
    }

    pub fn length(v: &GeoValue) -> Option<f64> {
        match v {
            GeoValue::Segment { start, end } | GeoValue::Vector { start, end } => {
                Some(start.distance(*end))
            }
            // --- dynamics ---
            GeoValue::Arc(a) => Some(a.length()),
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
    // --- locus --- stedet finnes også når punktet er udefinert akkurat nå.
    if let Definition::Locus { point, driver } = object.definition {
        return crate::locus::evaluate(state, point, driver);
    }
    let all_defined =
        object.parents.iter().all(|p| state.objects.get(p).is_some_and(|o| o.value.is_defined()));
    // --- dynamics --- en tekst vises selv om en verdi i den er udefinert.
    if !all_defined && object.kind != ObjectKind::Text {
        return GeoValue::Undefined;
    }
    try_evaluate(state, object).unwrap_or(GeoValue::Undefined).finite()
}

fn try_evaluate(state: &State, object: &GeoObject) -> Option<GeoValue> {
    use Definition as D;

    let value = |id: &ObjectId| state.objects.get(id).map(|o| &o.value);
    let point = |id: &ObjectId| value(id)?.as_point();
    let linear = |id: &ObjectId| -> Option<Linear> { value(id)?.as_linear() };
    let env = GeoEnv::new(state);
    let number = || -> Option<f64> {
        let expr = vectors::scalar(state, object.definition.expr()?);
        eval_f64(&expr, &env).ok().filter(|v| v.is_finite())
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
            // --- dynamics ---
            GeoValue::Arc(a) => GeoValue::Point(a.center),
            // --- conic ---
            GeoValue::Conic(c) => GeoValue::Point(c.center()?),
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
        // --- conic ---
        D::Tangent { point: p, circle, index } if matches!(value(circle)?, GeoValue::Conic(_)) => {
            let GeoValue::Conic(c) = value(circle)? else { return None };
            line(crate::tangent(c, point(p)?, *index))?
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
            let turn = radians(state, number()?);
            value(object)?.transformed(&Affine::rotation(point(center)?, turn))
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
        D::LineBisector { a, b, index } => {
            let (p, q) = (linear(a)?, linear(b)?);
            let (u, v) = (p.dir.unit()?, q.dir.unit()?);
            let meet = geom::linear_linear(unbounded(p), unbounded(q))?;
            let direction = if *index == 0 { u + v } else { u - v };
            line(Line::new(meet, direction))?
        }
        D::Root { object, index, from, to } => {
            GeoValue::Point(*graph::root_points(state, *object, *from, *to).get(*index)?)
        }
        D::Extremum { object, index, from, to } => {
            GeoValue::Point(*graph::extremum_points(state, *object, *from, *to).get(*index)?)
        }
        D::YIntercept { object } => GeoValue::Point(graph::y_intercept(state, *object)?),
        D::GraphIntersection { a, b, index, from, to } => {
            GeoValue::Point(*graph::intersections(state, *a, *b, *from, *to).get(*index)?)
        }
        // --- 3d ---
        D::Expression(_) if object.kind.is_space() => {
            GeoValue::Space(crate::space::evaluate(state, object.kind, object.effective_expr()?)?)
        }
        D::Expression(_) => expression_value(object.kind, object.effective_expr()?, &env)?,
        // --- conic ---
        D::Conic(def) => conic::evaluate(state, def)?,
        // --- inline ---
        D::Inline(def) => crate::inline::evaluate(state, def)?,
        // --- locus --- regnes ut i [`evaluate`].
        D::Locus { .. } => return None,
        // --- dynamics ---
        D::Shape(def) => crate::shapes::evaluate(state, def)?,
    })
}

/// En vinkel slik evaluatoren gir den, i radianer.
fn radians(state: &State, angle: f64) -> f64 {
    if state.degrees { angle.to_radians() } else { angle }
}

fn unbounded(l: Linear) -> Linear {
    Linear { min: f64::NEG_INFINITY, max: f64::INFINITY, ..l }
}

/// Linjen `lhs = rhs`, eller `None` når den degenererer (`0x = 1`).
fn equation_line(lhs: &Expr, rhs: &Expr, env: &GeoEnv<'_>) -> Option<Line> {
    let l = polynomial::linear(lhs, env)?;
    let r = polynomial::linear(rhs, env)?;
    let mut k = [l[0] - r[0], l[1] - r[1], l[2] - r[2]];
    // Retningen peker mot høyre, og oppover for loddrette linjer.
    if k[1] < 0.0 || (k[1] == 0.0 && k[0] > 0.0) {
        k = k.map(|v| -v);
    }
    let [a, b, c] = k;
    if !k.iter().all(|v| v.is_finite()) || (a == 0.0 && b == 0.0) {
        return None;
    }
    let origin = if b != 0.0 { Point2::new(0.0, -c / b) } else { Point2::new(-c / a, 0.0) };
    Line::new(origin, Point2::new(b, -a))
}

/// Kan et objekt av typen `kind` ha verdien? Tall og punkter er de leddene typen ikke kan sees av
/// uten verdien.
fn fits(kind: ObjectKind, value: &GeoValue) -> bool {
    match value {
        GeoValue::Number(_) => kind.is_numeric(),
        GeoValue::Point(_) => kind == ObjectKind::Point,
        GeoValue::Undefined => true,
        _ => !kind.is_numeric() && kind != ObjectKind::Point,
    }
}

fn expression_value(kind: ObjectKind, expr: &Expr, env: &GeoEnv<'_>) -> Option<GeoValue> {
    // --- lists --- lister og vektorregning.
    if let Some(value) = lists::value(env.state(), expr) {
        // `Element(l, n)` i en blandet liste kan peke på et ledd av en annen type enn den
        // objektet fikk da det ble laget; da er det udefinert.
        return fits(kind, &value).then_some(value);
    }
    if matches!(kind, ObjectKind::Point | ObjectKind::Vector)
        && let Some(value) = vectors::value(env.state(), expr)
    {
        return Some(value);
    }
    // --- /lists ---
    let eval = |e: &Expr| eval_f64(&vectors::scalar(env.state(), e), env).ok();
    let pair = |items: &[Expr]| Some(Point2::new(eval(items.first()?)?, eval(items.get(1)?)?));
    Some(match (kind, expr) {
        (ObjectKind::Function, _) => GeoValue::Function,
        (ObjectKind::Point, Expr::Tuple(items)) => GeoValue::Point(pair(items)?),
        (ObjectKind::Text, Expr::Text(text)) => GeoValue::Text(text.clone()),
        (ObjectKind::Text, _) => GeoValue::Text(expression::text_parts(expr)?.text.to_owned()),
        (ObjectKind::Line, Expr::Equation { lhs, rhs }) => {
            GeoValue::Line(equation_line(lhs, rhs, env)?)
        }
        (ObjectKind::Equation | ObjectKind::Inequality, _) => GeoValue::Implicit,
        // --- conic ---
        (ObjectKind::Conic, _) => {
            GeoValue::Conic(crate::Conic::from_coefficients(conic::coefficients(expr, env)?)?)
        }
        // --- matrix ---
        (ObjectKind::Matrix, Expr::Matrix(rows)) => GeoValue::Matrix(
            rows.iter()
                .map(|r| r.iter().map(eval).collect::<Option<Vec<_>>>())
                .collect::<Option<_>>()?,
        ),
        (ObjectKind::Matrix, _) => return None,
        // --- ode ---
        (ObjectKind::Curve, e) if crate::ode::is_call(e) => {
            let (from, to) = crate::ode::range(env, e)?;
            GeoValue::Curve { from, to }
        }
        (ObjectKind::Curve, _) => {
            let c = expression::curve_parts(expr)?;
            let (from, to) = (eval(c.from)?, eval(c.to)?);
            (from < to).then_some(GeoValue::Curve { from, to })?
        }
        (ObjectKind::Angle, _) => {
            GeoValue::Angle(AngleValue { radians: radians(env.state(), eval(expr)?), arc: None })
        }
        _ => GeoValue::Number(eval(expr)?),
    })
}

/// Punktet med gitt parameter på en bærer.
pub(crate) fn point_at(carrier: &GeoValue, param: f64) -> Option<Point2> {
    match carrier {
        GeoValue::Circle { center, radius } => Some(*center + Point2::polar(param) * *radius),
        // --- dynamics ---
        GeoValue::Arc(a) => Some(a.at(param.clamp(0.0, 1.0))),
        GeoValue::Polygon(points) => geom::polygon_at(points, param),
        // --- conic ---
        GeoValue::Conic(c) => c.point_at(param),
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
        // --- dynamics ---
        GeoValue::Arc(a) => Some(a.project(p)),
        GeoValue::Polygon(points) => Some(geom::polygon_project(points, p)),
        // --- conic ---
        GeoValue::Conic(c) => c.project(p),
        other => other.as_linear().map(|l| l.project(p)),
    }
}
