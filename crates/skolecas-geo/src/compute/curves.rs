//! Kurver: skjæringspunktene mellom dem og punktene som er bundet til dem.

use crate::conic;
use crate::geom::{self, Point2};
use crate::polyline;
use crate::{GeoValue, ObjectKind};

/// Hvor mange skjæringspunkter to kurvetyper høyst kan ha.
pub(crate) fn intersection_count(a: ObjectKind, b: ObjectKind) -> usize {
    // Et sted er en polylinje med vilkårlig mange stykker; antallet følger verdiene ([`total`]).
    if a == ObjectKind::Locus || b == ObjectKind::Locus {
        return polyline::MAX_INTERSECTIONS;
    }
    // En rett kurve møter et kjeglesnitt i to punkter, to krumme i fire.
    if a == ObjectKind::Conic || b == ObjectKind::Conic {
        return if a.is_straight() || b.is_straight() { 2 } else { 4 };
    }
    let round = |k| matches!(k, ObjectKind::Circle | ObjectKind::Arc);
    if round(a) || round(b) { 2 } else { 1 }
}

/// Alle skjæringene mellom to kurver når én av dem er et sted, stigende etter `x` og så `y`.
fn locus_intersections(a: &GeoValue, b: &GeoValue) -> Vec<Point2> {
    match (a, b) {
        (GeoValue::Locus(lines), other) | (other, GeoValue::Locus(lines)) => {
            let mut all = polyline::intersections(lines, other);
            all.truncate(polyline::MAX_INTERSECTIONS);
            all
        }
        _ => Vec::new(),
    }
}

/// Hvor mange skjæringspunkter kurvene har akkurat nå; for to steder følger antallet verdiene,
/// ellers er det det høyeste mulige.
pub(crate) fn total(a: &GeoValue, ka: ObjectKind, b: &GeoValue, kb: ObjectKind) -> usize {
    if ka == ObjectKind::Locus || kb == ObjectKind::Locus {
        locus_intersections(a, b).len()
    } else {
        intersection_count(ka, kb)
    }
}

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

/// Skjæringspunkt nr. `index` mellom to kurver.
pub(crate) fn intersect(a: &GeoValue, b: &GeoValue, index: usize) -> Option<Point2> {
    // Nummeret på et sted er rekkefølgen etter `x`, så `y`; ikke retningen på en linje.
    if matches!(a, GeoValue::Locus(_)) || matches!(b, GeoValue::Locus(_)) {
        return locus_intersections(a, b).get(index).copied();
    }
    // En bue skjærer som sirkelen sin, der punktet ligger på buen.
    if let GeoValue::Arc(arc) = a {
        let circle = GeoValue::Circle { center: arc.center, radius: arc.radius };
        return intersect(&circle, b, index).filter(|p| arc.spans(*p));
    }
    if let GeoValue::Arc(arc) = b {
        let circle = GeoValue::Circle { center: arc.center, radius: arc.radius };
        return intersect(a, &circle, index).filter(|p| arc.spans(*p));
    }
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

/// Punktet med gitt parameter på en bærer.
pub(crate) fn point_at(carrier: &GeoValue, param: f64) -> Option<Point2> {
    match carrier {
        GeoValue::Circle { center, radius } => Some(*center + Point2::polar(param) * *radius),
        GeoValue::Arc(a) => Some(a.at(param.clamp(0.0, 1.0))),
        GeoValue::Polygon(points) => geom::polygon_at(points, param),
        GeoValue::Conic(c) => c.point_at(param),
        GeoValue::Locus(lines) => polyline::at(lines, param),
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
        GeoValue::Arc(a) => Some(a.project(p)),
        GeoValue::Polygon(points) => Some(geom::polygon_project(points, p)),
        GeoValue::Conic(c) => c.project(p),
        GeoValue::Locus(lines) => polyline::project(lines, p),
        other => other.as_linear().map(|l| l.project(p)),
    }
}
