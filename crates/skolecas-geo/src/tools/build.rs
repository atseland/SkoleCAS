//! Det valgene blir til.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, Op, TextOp};
use skolecas_expr::msg;

use super::Tool;
use super::resolve::{Choice, Pick, intersections_between};
use crate::compute::{project, total};
use crate::construction::literal;
use crate::picks::Picks;
use crate::{
    Construction, Definition, GeoError, ObjectId, ObjectKind, Point2, ShapeDef, SliderSpec,
};

/// Opprett det `tool` lager av valgene. `at` er der det siste klikket var, `view` `x`-intervallet
/// grafer søkes i.
pub(super) fn build(
    c: &mut Construction,
    tool: Tool,
    picks: &Picks<Pick>,
    value: Option<&Expr>,
    at: Point2,
    view: (f64, f64),
) -> Result<Vec<ObjectId>, GeoError> {
    use Definition as D;
    use Tool as T;

    // En tekst på et nytt sted lager ikke noe punkt.
    if tool == T::Text {
        return text(c, picks.first(), value);
    }

    let mut created = Vec::new();
    let ids = picks.create(c, &mut created)?;
    let kinds: Vec<ObjectKind> = picks.iter().map(|p| p.kind).collect();
    let required = || value.cloned().ok_or(GeoError::InvalidDefinition(msg!("tool.needsValue")));
    // Verktøy der rekkefølgen på punkt og annet objekt er valgfri.
    let point_last = |ids: &[ObjectId]| {
        if kinds.first() == Some(&ObjectKind::Point) { (ids[1], ids[0]) } else { (ids[0], ids[1]) }
    };

    let definitions: Vec<Definition> = match (tool, ids.as_slice()) {
        (T::Point | T::Move, _) => Vec::new(),
        (T::Slider, _) => {
            created.push(slider(c, value, at)?);
            Vec::new()
        }
        (T::PointOnObject, [carrier]) => {
            let param = c.value(*carrier).and_then(|v| project(v, at)).unwrap_or(0.0);
            vec![D::PointOnObject { object: *carrier, param }]
        }
        (T::Intersect, [a, b]) => intersection_points(c, [*a, *b], &kinds, view)?,
        (T::Midpoint, [object]) => vec![D::Center { object: *object }],
        (T::Midpoint, [a, b]) => vec![D::Midpoint { a: *a, b: *b }],
        (T::Line, [a, b]) => vec![D::LineThrough { a: *a, b: *b }],
        (T::Segment, [a, b]) => vec![D::Segment { a: *a, b: *b }],
        (T::SegmentFixedLength, [from]) => {
            let length = required()?;
            let end = c.add(D::PointAtDistance { from: *from, length, angle: 0.0 })?;
            created.push(end);
            vec![D::Segment { a: *from, b: end }]
        }
        (T::Ray, [a, b]) => vec![D::Ray { start: *a, through: *b }],
        (T::Vector, [a, b]) => vec![D::Vector { from: *a, to: *b }],
        (T::Parallel, [_, _]) => {
            let (line, point) = point_last(&ids);
            vec![D::Parallel { line, point }]
        }
        (T::Perpendicular, [_, _]) => {
            let (line, point) = point_last(&ids);
            vec![D::Perpendicular { line, point }]
        }
        (T::PerpBisector, [segment]) => vec![D::SegmentBisector { segment: *segment }],
        (T::PerpBisector, [a, b]) => vec![D::PerpendicularBisector { a: *a, b: *b }],
        (T::AngleBisector, [a, v, b]) => vec![D::AngleBisector { a: *a, vertex: *v, c: *b }],
        (T::AngleBisector, [a, b]) => {
            (0..2).map(|index| D::LineBisector { a: *a, b: *b, index }).collect()
        }
        (T::Tangents, [_, _]) => {
            let (circle, point) = point_last(&ids);
            // Fra et punkt på et kjeglesnitt går det bare én tangent.
            let count = crate::conic::tangent_count(&c.state, point, circle);
            (0..count).map(|index| D::Tangent { point, circle, index }).collect()
        }
        (T::Ellipse, [f1, f2, p]) => {
            vec![D::Conic(crate::ConicDef::EllipsePoint { f1: *f1, f2: *f2, point: *p })]
        }
        (T::Hyperbola, [f1, f2, p]) => {
            vec![D::Conic(crate::ConicDef::HyperbolaPoint { f1: *f1, f2: *f2, point: *p })]
        }
        (T::Parabola, [_, _]) => {
            let (directrix, focus) = point_last(&ids);
            vec![D::Conic(crate::ConicDef::Parabola { focus, directrix })]
        }
        (T::ConicFivePoints, ids) => {
            let points =
                ids.try_into().map_err(|_| GeoError::InvalidDefinition(msg!("tool.needsPicks")))?;
            vec![D::Conic(crate::ConicDef::FivePoints { points })]
        }
        (T::Locus, [point, driver]) => vec![D::Locus { point: *point, driver: *driver }],
        (T::Centroid, [polygon]) => {
            vec![D::Shape(ShapeDef::CentroidPolygon { polygon: *polygon })]
        }
        (T::Centroid, [a, b, p]) => {
            vec![D::Shape(ShapeDef::Centroid { points: [*a, *b, *p] })]
        }
        (T::Median, [a, b, p]) => vec![D::Shape(ShapeDef::Median { points: [*a, *b, *p] })],
        (T::Circumcenter, [a, b, p]) => {
            vec![D::Shape(ShapeDef::Circumcenter { points: [*a, *b, *p] })]
        }
        (T::Incenter, [a, b, p]) => {
            vec![D::Shape(ShapeDef::Incenter { points: [*a, *b, *p] })]
        }
        (T::Incircle, [a, b, p]) => {
            vec![D::Shape(ShapeDef::Incircle { points: [*a, *b, *p] })]
        }
        (T::Arc, [a, b, p]) => vec![D::Shape(ShapeDef::Arc { points: [*a, *b, *p] })],
        (T::Sector, [a, b, p]) => vec![D::Shape(ShapeDef::Sector { points: [*a, *b, *p] })],
        (T::ArcThrough, [a, b, p]) => {
            vec![D::Shape(ShapeDef::ArcThrough { points: [*a, *b, *p] })]
        }
        (T::SectorThrough, [a, b, p]) => {
            vec![D::Shape(ShapeDef::SectorThrough { points: [*a, *b, *p] })]
        }
        (T::Semicircle, [a, b]) => {
            vec![D::Shape(ShapeDef::Semicircle { points: [*a, *b] })]
        }
        (T::Compass, [segment, center]) => {
            vec![D::Shape(ShapeDef::CompassSegment { segment: *segment, center: *center })]
        }
        (T::Compass, [a, b, m]) => {
            vec![D::Shape(ShapeDef::Compass { points: [*a, *b, *m] })]
        }
        (T::Polygon, _) => polygon_with_sides(c, &ids),
        (T::RegularPolygon, [a, b]) => {
            let n = corner_count(c, &required()?)?;
            let polygon = c.add(D::RegularPolygon { a: *a, b: *b, n })?;
            created.push(polygon);
            (2..n as usize).map(|index| D::PolygonVertex { polygon, index }).collect()
        }
        (T::CircleCenterPoint, [center, through]) => {
            vec![D::CircleCenterPoint { center: *center, through: *through }]
        }
        (T::CircleCenterRadius, [center]) => {
            vec![D::CircleCenterRadius { center: *center, radius: required()? }]
        }
        (T::Circle3Points, [a, b, p]) => vec![D::CircleThreePoints { a: *a, b: *b, c: *p }],
        (T::Angle, [a, v, b]) => vec![D::Angle { a: *a, vertex: *v, c: *b }],
        (T::Distance, [a, b]) => vec![D::Distance { a: *a, b: *b }],
        (T::Area, [object]) => vec![D::Area { object: *object }],
        (T::Slope, [line]) => vec![D::Slope { line: *line }],
        (T::Reflect, [object, mirror]) => {
            vec![D::Reflect { object: *object, mirror: *mirror }]
        }
        (T::Rotate, [object, center]) => {
            vec![D::Rotate { object: *object, center: *center, angle: required()? }]
        }
        (T::Translate, [object, vector]) => {
            vec![D::Translate { object: *object, vector: *vector }]
        }
        (T::Dilate, [object, center]) => {
            vec![D::Dilate { object: *object, center: *center, factor: required()? }]
        }
        _ => return Err(GeoError::InvalidDefinition(msg!("tool.needsPicks"))),
    };
    for definition in definitions {
        created.extend(c.add_with_companions(None, definition)?);
    }
    Ok(created)
}

/// En glider på stedet, med verdien som startverdi.
fn slider(c: &mut Construction, value: Option<&Expr>, at: Point2) -> Result<ObjectId, GeoError> {
    let initial = match value {
        Some(e) => c.eval(e)?,
        None => 1.0,
    };
    let spec = SliderSpec { position: Some(at), ..SliderSpec::default() };
    c.add_slider(None, initial, spec)
}

/// Skjæringspunktene mellom to objekter. Rette kurver og sirkler gir alle punktene som kan finnes;
/// med kjeglesnitt og grafer lages bare de som finnes.
fn intersection_points(
    c: &Construction,
    [a, b]: [ObjectId; 2],
    kinds: &[ObjectKind],
    view: (f64, f64),
) -> Result<Vec<Definition>, GeoError> {
    if kinds.iter().all(|k| k.is_intersectable()) && !kinds.contains(&ObjectKind::Conic) {
        let (first, second) = (c.get(a), c.get(b));
        let count = first.zip(second).map_or(0, |(f, s)| total(&f.value, f.kind, &s.value, s.kind));
        return Ok((0..count).map(|index| Definition::Intersection { a, b, index }).collect());
    }
    let found: Vec<Definition> = intersections_between(c, a, b, view)
        .into_iter()
        .map(|(definition, _)| definition)
        .collect();
    if found.is_empty() {
        return Err(GeoError::InvalidDefinition(msg!("geo.noIntersectionPoints")));
    }
    Ok(found)
}

/// Mangekanten og sidene som ikke er tegnet fra før.
fn polygon_with_sides(c: &Construction, ids: &[ObjectId]) -> Vec<Definition> {
    let mut definitions = vec![Definition::Polygon { points: ids.to_vec() }];
    for (i, a) in ids.iter().enumerate() {
        let b = ids[(i + 1) % ids.len()];
        let drawn = c.objects().any(|o| {
            matches!(o.definition, Definition::Segment { a: p, b: q }
                if (p, q) == (*a, b) || (p, q) == (b, *a))
        });
        if !drawn {
            definitions.push(Definition::Segment { a: *a, b });
        }
    }
    definitions
}

fn corner_count(c: &Construction, value: &Expr) -> Result<u32, GeoError> {
    let n = c.eval(value)?;
    if n.fract() != 0.0 || !(3.0..=360.0).contains(&n) {
        return Err(GeoError::InvalidDefinition(msg!("tool.cornerCount")));
    }
    Ok(n as u32)
}

/// Teksten i punktet som er valgt, eller på stedet det ble klikket.
fn text(
    c: &mut Construction,
    pick: Option<&Pick>,
    value: Option<&Expr>,
) -> Result<Vec<ObjectId>, GeoError> {
    let missing = GeoError::InvalidDefinition(msg!("tool.needsValue"));
    let (Some(pick), Some(text @ Expr::Text(written))) = (pick, value) else {
        return Err(missing);
    };
    if written.trim().is_empty() {
        return Err(GeoError::InvalidDefinition(msg!("tool.emptyText")));
    }
    let at = match &pick.choice {
        Choice::Existing(id) => {
            Expr::symbol(c.get(*id).ok_or(GeoError::UnknownObject(*id))?.name.clone())
        }
        Choice::New(_) => {
            let round = |v: f64| (v * 100.0).round() / 100.0;
            Expr::Tuple(vec![literal(round(pick.position.x))?, literal(round(pick.position.y))?])
        }
    };
    c.input(Expr::call(commands::norwegian(Op::Text(TextOp::Plain)), vec![text.clone(), at]))
}
