//! Polylinjer som bane: punkter på et sted og skjæringer med det.
//!
//! Alt bygger på verdien `Vec<Vec<Point2>>` (flere grener), ikke på hva som lagde den. Et
//! geometrisk sted, en `Polylinje(liste)` og en ODE-løsning er derfor like gode bærere.

use crate::geom::{self, Point2};
use crate::{GeoValue, conic};

/// Største antall skjæringspunkter med et sted som får nummer (som `MAX_CROSSINGS` i verktøyene).
pub(crate) const MAX_INTERSECTIONS: usize = 50;

fn segments(lines: &[Vec<Point2>]) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    lines
        .iter()
        .flat_map(|line| line.windows(2).map(|w| (w[0], w[1])))
        .filter(|(a, b)| a.is_finite() && b.is_finite())
}

/// Samlet buelengde over alle grener.
pub(crate) fn length(lines: &[Vec<Point2>]) -> f64 {
    segments(lines).map(|(a, b)| a.distance(b)).sum()
}

/// En enkelt gren som ender der den begynner: parameteren går da rundt i stedet for å stoppe.
pub(crate) fn is_closed(lines: &[Vec<Point2>]) -> bool {
    matches!(lines, [line] if line.len() >= 3 && line[0].coincides(line[line.len() - 1]))
}

/// Punktet en andel `f` av den samlede buelengden fra begynnelsen av første gren. Andelen holdes
/// innenfor 0 til 1, men går rundt for en lukket kurve.
pub(crate) fn at(lines: &[Vec<Point2>], f: f64) -> Option<Point2> {
    let total = length(lines);
    let f = if is_closed(lines) { f.rem_euclid(1.0) } else { f.clamp(0.0, 1.0) };
    let mut left = f * total;
    let mut last = None;
    for (a, b) in segments(lines) {
        let len = a.distance(b);
        last = Some(b);
        if len > 0.0 && left <= len {
            return Some(geom::segment(a, b).at(left / len));
        }
        left -= len;
    }
    last.or_else(|| lines.iter().flatten().find(|p| p.is_finite()).copied())
}

/// Andelen av buelengden fram til punktet på kurven nærmest `p`.
pub(crate) fn project(lines: &[Vec<Point2>], p: Point2) -> Option<f64> {
    let total = length(lines);
    let mut walked = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for (a, b) in segments(lines) {
        let side = geom::segment(a, b);
        let t = side.project(p);
        let dist = p.distance(side.at(t));
        let len = a.distance(b);
        if best.is_none_or(|(d, _)| dist < d) {
            best = Some((dist, walked + t * len));
        }
        walked += len;
    }
    let (_, along) = best?;
    Some(if total > 0.0 { (along / total).clamp(0.0, 1.0) } else { 0.0 })
}

/// Stigende etter `x`, så `y`, uten dubletter der to linjestykker møtes i et hjørne.
fn ordered(mut found: Vec<Point2>) -> Vec<Point2> {
    found.retain(|p| p.is_finite());
    found.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    found.dedup_by(|a, b| a.coincides(*b));
    found
}

/// Skjæringene mellom kurven og en annen kurve, stigende etter `x` og så `y`: nr. 1 er punktet
/// lengst til venstre. Nummeret følger posisjonen og er dermed uavhengig av hvordan kurven er
/// samplet. `other` kan være rett kurve, sirkel, bue, kjeglesnitt eller et annet sted.
pub(crate) fn intersections(lines: &[Vec<Point2>], other: &GeoValue) -> Vec<Point2> {
    let mut found = Vec::new();
    match other {
        GeoValue::Locus(others) => {
            for (a, b) in segments(lines) {
                let first = geom::segment(a, b);
                found.extend(
                    segments(others)
                        .filter_map(|(c, d)| geom::linear_linear(first, geom::segment(c, d))),
                );
            }
        }
        GeoValue::Arc(arc) => {
            for (a, b) in segments(lines) {
                let side = geom::segment(a, b);
                found.extend(
                    geom::linear_circle(side, arc.center, arc.radius)
                        .into_iter()
                        .flatten()
                        .filter(|p| arc.spans(*p)),
                );
            }
        }
        GeoValue::Conic(c) => {
            for (a, b) in segments(lines) {
                found.extend(conic::linear_conic(geom::segment(a, b), c).into_iter().flatten());
            }
        }
        other => {
            for (a, b) in segments(lines) {
                let side = geom::segment(a, b);
                if let Some((center, radius)) = other.as_circle() {
                    found.extend(geom::linear_circle(side, center, radius).into_iter().flatten());
                } else if let Some(l) = other.as_linear() {
                    found.extend(geom::linear_linear(side, l));
                }
            }
        }
    }
    ordered(found)
}

/// Skjæringene mellom kurven og grafen `y = f(x)` med `x` i `[from, to]`: der `f(x) - y` skifter
/// fortegn mellom to punkter, finnes punktet ved halvering langs linjestykket. En skjæring som
/// ligger tettere enn samplingen (to krysninger i samme linjestykke) blir ikke funnet.
pub(crate) fn with_function(
    lines: &[Vec<Point2>],
    f: &dyn Fn(f64) -> f64,
    from: f64,
    to: f64,
) -> Vec<Point2> {
    let h = |p: Point2| f(p.x) - p.y;
    let mut found = Vec::new();
    for (a, b) in segments(lines) {
        let (ha, hb) = (h(a), h(b));
        if ha == 0.0 {
            found.push(a);
        }
        if hb == 0.0 {
            found.push(b);
        }
        // Ikke et fortegnsskifte (også når en verdi er udefinert).
        if ha.is_nan() || hb.is_nan() || ha * hb >= 0.0 {
            continue;
        }
        let side = geom::segment(a, b);
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let hm = h(side.at(mid));
            if hm.is_nan() {
                break;
            }
            if hm * ha > 0.0 { lo = mid } else { hi = mid }
        }
        found.push(side.at(0.5 * (lo + hi)));
    }
    found.retain(|p| p.x >= from && p.x <= to);
    ordered(found)
}

/// Hvorfor en kurve ikke gir en y-verdi ved en x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValueError {
    /// Kurven er ikke en graf: se [`value_at`].
    NotGraph,
    /// Kurven har ingen punkter ved `x`, enten utenfor x-området eller i et hull mellom grener.
    NoValue,
}

/// y-verdien til kurven ved `x`, ved lineær interpolasjon mellom nabopunktene.
///
/// Kurven er en **graf** når hver gren (uten udefinerte punkter) har strengt stigende eller strengt
/// synkende x, og grenenes x-områder ikke overlapper (de kan møtes i ett punkt med samme y). Da
/// har hver x høyst én y-verdi, og et knekkpunkt gir punktets egen y. En kurve som ikke er en
/// graf, gir [`ValueError::NotGraph`] for alle x, uansett om x ligger der den er entydig.
pub(crate) fn value_at(lines: &[Vec<Point2>], x: f64) -> Result<f64, ValueError> {
    if x.is_nan() {
        return Err(ValueError::NoValue);
    }
    // x-området til hver gren, med `true` når den stiger.
    let mut ranges: Vec<(f64, f64, usize)> = Vec::with_capacity(lines.len());
    let mut rising = vec![true; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        let mut points = line.iter().filter(|p| p.is_finite());
        let Some(first) = points.next() else { continue };
        let (mut previous, mut lo, mut hi, mut direction) = (*first, first.x, first.x, 0.0_f64);
        for p in points {
            let step = p.x - previous.x;
            if step == 0.0 {
                // Samme punkt to ganger er harmløst; et loddrett stykke er ikke en graf.
                if p.y != previous.y {
                    return Err(ValueError::NotGraph);
                }
                continue;
            }
            if direction != 0.0 && step.signum() != direction {
                return Err(ValueError::NotGraph);
            }
            direction = step.signum();
            (previous, lo, hi) = (*p, lo.min(p.x), hi.max(p.x));
        }
        rising[i] = direction >= 0.0;
        ranges.push((lo, hi, i));
    }
    ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
    for w in ranges.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b.0 < a.1 {
            return Err(ValueError::NotGraph);
        }
        if b.0 == a.1 {
            // De møtes i én x: y må være den samme.
            let end = |i: usize, at: f64| {
                lines[i].iter().find(|p| p.is_finite() && p.x == at).map(|p| p.y)
            };
            match (end(a.2, a.1), end(b.2, b.0)) {
                (Some(u), Some(v)) if u == v => {}
                _ => return Err(ValueError::NotGraph),
            }
        }
    }
    let &(_, _, i) =
        ranges.iter().find(|(lo, hi, _)| *lo <= x && x <= *hi).ok_or(ValueError::NoValue)?;
    let points: Vec<Point2> = lines[i].iter().filter(|p| p.is_finite()).copied().collect();
    // Stigende rekkefølge å lete i.
    let at = |k: usize| if rising[i] { points[k] } else { points[points.len() - 1 - k] };
    let n = points.len();
    let (mut low, mut high) = (0, n - 1);
    while high - low > 1 {
        let mid = (low + high) / 2;
        if at(mid).x <= x { low = mid } else { high = mid }
    }
    let (a, b) = (at(low), at(high));
    Ok(if b.x == a.x { a.y } else { a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(x, y)
    }

    #[test]
    fn parameter_is_a_share_of_arc_length_over_all_branches() {
        let lines = vec![vec![p(0.0, 0.0), p(2.0, 0.0)], vec![p(10.0, 0.0), p(12.0, 0.0)]];
        assert_eq!(at(&lines, 0.25), Some(p(1.0, 0.0)));
        assert_eq!(at(&lines, 0.75), Some(p(11.0, 0.0)));
        assert_eq!(at(&lines, 5.0), Some(p(12.0, 0.0)));
        assert!((project(&lines, p(11.0, 3.0)).unwrap() - 0.75).abs() < 1e-12);
    }

    #[test]
    fn a_closed_branch_wraps_around() {
        let square = vec![vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 0.0)]];
        let wrapped = at(&square, 1.25).unwrap();
        let direct = at(&square, 0.25).unwrap();
        assert!(wrapped.coincides(direct));
    }

    /// Den samme banen med ekstra punkter på hvert stykke, som en finere sampling.
    fn refined(lines: &[Vec<Point2>]) -> Vec<Vec<Point2>> {
        lines
            .iter()
            .map(|line| {
                let mut out = Vec::new();
                for w in line.windows(2) {
                    out.push(w[0]);
                    out.push(w[0].midpoint(w[1]));
                }
                out.extend(line.last());
                out
            })
            .collect()
    }

    #[test]
    fn parameter_and_numbering_survive_resampling() {
        let coarse =
            vec![vec![p(-4.0, 3.0), p(-2.0, -1.0), p(0.0, 2.0), p(3.0, -2.0), p(5.0, 4.0)]];
        let fine = refined(&coarse);
        for f in [0.0, 0.1, 0.37, 0.5, 0.9, 1.0] {
            let (a, b) = (at(&coarse, f).unwrap(), at(&fine, f).unwrap());
            assert!(a.coincides(b), "{f}: {a:?} {b:?}");
            let (u, v) = (project(&coarse, a).unwrap(), project(&fine, a).unwrap());
            assert!((u - v).abs() < 1e-9, "{f}: {u} {v}");
        }
        let line = GeoValue::Line(crate::value::Line::new(p(0.0, 0.0), p(1.0, 0.0)).unwrap());
        let (a, b) = (intersections(&coarse, &line), intersections(&fine, &line));
        assert_eq!(a.len(), 4);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert!(x.coincides(*y), "{x:?} {y:?}");
        }
        assert!(a.windows(2).all(|w| w[0].x <= w[1].x));
    }
}
