//! Kurver: skjæringspunktene mellom dem og punktene som er bundet til dem.

use std::cell::RefCell;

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

type Lines = Vec<Vec<Point2>>;

thread_local! {
    /// Svarene for de siste parene av steder: (første, andre, skjæringene). Hvert nummererte
    /// skjæringspunkt og antallet spør om hele lista, så den huskes mellom spørsmålene.
    /// Nøkkelen er selve punktene (sammenlignet bit for bit), så en endret kurve gir aldri et
    /// gammelt svar og ingenting må ugyldiggjøres for hånd.
    static RECENT: RefCell<Vec<(Lines, Lines, Vec<Point2>)>> = const { RefCell::new(Vec::new()) };
}

/// Hvor mange par av steder som huskes.
const REMEMBERED: usize = 4;

fn same_lines(a: &[Vec<Point2>], b: &[Vec<Point2>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(u, v)| {
            u.len() == v.len()
                && u.iter()
                    .zip(v)
                    .all(|(p, q)| p.x.to_bits() == q.x.to_bits() && p.y.to_bits() == q.y.to_bits())
        })
}

/// Skjæringene mellom to steder, fra det som er husket når kurvene er de samme.
fn remembered(
    a: &[Vec<Point2>],
    b: &[Vec<Point2>],
    compute: impl FnOnce() -> Vec<Point2>,
) -> Vec<Point2> {
    let known = RECENT.with_borrow(|recent| {
        recent.iter().find(|(u, v, _)| same_lines(u, a) && same_lines(v, b)).map(|e| e.2.clone())
    });
    known.unwrap_or_else(|| {
        let all = compute();
        RECENT.with_borrow_mut(|recent| {
            if recent.len() >= REMEMBERED {
                recent.remove(0);
            }
            recent.push((a.to_vec(), b.to_vec(), all.clone()));
        });
        all
    })
}

/// Alle skjæringene mellom to kurver når én av dem er et sted, stigende etter `x` og så `y`.
fn locus_intersections(a: &GeoValue, b: &GeoValue) -> Vec<Point2> {
    match (a, b) {
        (GeoValue::Locus(lines), GeoValue::Locus(others)) => remembered(lines, others, || {
            let mut all = polyline::intersections(lines, b);
            all.truncate(polyline::MAX_INTERSECTIONS);
            all
        }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// `f` samplet i 5000 punkter fra 0 til 250.
    fn sampled(f: fn(f64) -> f64) -> GeoValue {
        let line =
            (0..5000).map(|k| Point2::new(f64::from(k) * 0.05, f(f64::from(k) * 0.05))).collect();
        GeoValue::Locus(vec![line])
    }

    #[test]
    fn many_numbered_crossings_of_two_dense_polylines_stay_fast() {
        let (sin, cos) = (sampled(f64::sin), sampled(f64::cos));
        let start = Instant::now();
        let found: Vec<Point2> =
            (0..polyline::MAX_INTERSECTIONS).filter_map(|n| intersect(&sin, &cos, n)).collect();
        let time = start.elapsed();
        eprintln!("{} skjæringer nummerert på {time:?}", found.len());
        // sin t = cos t ved t = π/4 + nπ; 250 / π gir 80 treff, men høyst 50 får nummer.
        assert_eq!(found.len(), polyline::MAX_INTERSECTIONS);
        for (n, p) in found.iter().enumerate() {
            let want = std::f64::consts::FRAC_PI_4 + n as f64 * std::f64::consts::PI;
            assert!((p.x - want).abs() < 0.01, "{n}: {p:?} mot {want}");
        }
        assert!(intersect(&sin, &cos, polyline::MAX_INTERSECTIONS).is_none());
        // Parene byttet om gir de samme punktene.
        let (u, v) = (intersect(&cos, &sin, 7).unwrap(), intersect(&sin, &cos, 7).unwrap());
        assert!(u.coincides(v));
        assert!(time.as_millis() < 200, "{time:?}");
    }
}
