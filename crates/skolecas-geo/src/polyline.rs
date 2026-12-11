//! Polylinjer som bane: punkter på et sted og skjæringer med det.
//!
//! Alt bygger på verdien `Vec<Vec<Point2>>` (flere grener), ikke på hva som lagde den. Et
//! geometrisk sted, en `Polylinje(liste)` og en ODE-løsning er derfor like gode bærere.

use crate::geom::{self, Point2};
use skolecas_num::roots_in_checked;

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

/// Så mange linjestykker i hver blokk i [`locus_locus`].
const BLOCK: usize = 32;

/// Skjæringene mellom to polylinjer. De påfølgende linjestykkene til `others` samles i blokker med
/// avgrensningsboks; et linjestykke i `lines` sjekkes bare mot stykkene i blokkene boksen treffer.
/// Svaret er det samme som å sjekke alle par, men tiden følger antall stykker i stedet for
/// produktet av dem.
fn locus_locus(lines: &[Vec<Point2>], others: &[Vec<Point2>]) -> Vec<Point2> {
    let sides: Vec<(Point2, Point2)> = segments(others).collect();
    // (min x, maks x, min y, maks y) for hver blokk.
    let boxed = |part: &[(Point2, Point2)]| {
        part.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY),
            |(x0, x1, y0, y1), (a, b)| {
                (
                    x0.min(a.x).min(b.x),
                    x1.max(a.x).max(b.x),
                    y0.min(a.y).min(b.y),
                    y1.max(a.y).max(b.y),
                )
            },
        )
    };
    let blocks: Vec<_> = sides.chunks(BLOCK).map(boxed).collect();
    let mut found = Vec::new();
    for (a, b) in segments(lines) {
        let (x0, x1, y0, y1) = boxed(&[(a, b)]);
        // Rommer toleransen i `linear_linear` med god margin.
        let margin = 1e-7 * (1.0 + x0.abs().max(x1.abs()).max(y0.abs()).max(y1.abs()));
        let first = geom::segment(a, b);
        for (block, part) in blocks.iter().zip(sides.chunks(BLOCK)) {
            let apart = x1 + margin < block.0
                || x0 - margin > block.1
                || y1 + margin < block.2
                || y0 - margin > block.3;
            if !apart {
                found.extend(
                    part.iter()
                        .filter_map(|(c, d)| geom::linear_linear(first, geom::segment(*c, *d))),
                );
            }
        }
    }
    found
}

/// Skjæringene mellom kurven og en annen kurve, stigende etter `x` og så `y`: nr. 1 er punktet
/// lengst til venstre. Nummeret følger posisjonen og er dermed uavhengig av hvordan kurven er
/// samplet. `other` kan være rett kurve, sirkel, bue, kjeglesnitt eller et annet sted.
pub(crate) fn intersections(lines: &[Vec<Point2>], other: &GeoValue) -> Vec<Point2> {
    let mut found = Vec::new();
    match other {
        GeoValue::Locus(others) => {
            found = locus_locus(lines, others);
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

/// Hvor mange funksjonsverdier nullpunktsøket høyst bruker på stykker som bare ligger nær grafen.
const TOUCH_BUDGET: u64 = 400_000;

/// Skjæringene mellom kurven og grafen `y = f(x)` med `x` i `[from, to]`.
///
/// Et linjestykke gir et punkt der `f(x) - y` skifter fortegn (halvering) eller er null i et
/// hjørne. Et stykke som bare berører grafen, har ikke fortegnsskifte; der er `f(x) - y` minst et
/// sted inne i stykket, og nullpunktsøket til motoren ([`roots_in_checked`]) finner røttene. Et
/// punkt gjelder bare når det ligger på grafen: ved en pol skifter fortegnet uten at kurvene
/// møtes. En skjæring som ligger tettere enn samplingen (to krysninger i samme stykke) uten at
/// stykket berører grafen mellom dem, blir ikke funnet.
pub(crate) fn with_function(
    lines: &[Vec<Point2>],
    f: &dyn Fn(f64) -> f64,
    from: f64,
    to: f64,
) -> Vec<Point2> {
    const PROBES: usize = 8;
    let h = |p: Point2| f(p.x) - p.y;
    // Ligger punktet på grafen? `f` må være endelig der og avviket lite i forhold til størrelsen.
    let on_graph = |p: Point2| {
        let y = f(p.x);
        y.is_finite() && (y - p.y).abs() <= 1e-6 * (1.0 + p.y.abs())
    };
    let spent = std::cell::Cell::new(0u64);
    let mut found = Vec::new();
    for (a, b) in segments(lines) {
        let side = geom::segment(a, b);
        let along: [f64; PROBES + 1] =
            std::array::from_fn(|i| h(side.at(i as f64 / PROBES as f64)));
        let at = |i: usize| i as f64 / PROBES as f64;
        let mut crossed = false;
        for i in 0..=PROBES {
            if along[i] == 0.0 {
                found.push(side.at(at(i)));
                crossed = true;
            }
            if i < PROBES
                && along[i] * along[i + 1] < 0.0
                && along[i].is_finite()
                && along[i + 1].is_finite()
            {
                crossed = true;
                let (mut lo, mut hi) = (at(i), at(i + 1));
                for _ in 0..60 {
                    let mid = f64::midpoint(lo, hi);
                    let hm = h(side.at(mid));
                    if hm.is_nan() {
                        break;
                    }
                    if hm * along[i] > 0.0 { lo = mid } else { hi = mid }
                }
                let p = side.at(f64::midpoint(lo, hi));
                if on_graph(p) {
                    found.push(p);
                }
            }
        }
        if crossed {
            continue;
        }
        // Uten fortegnsskifte kan stykket likevel røre grafen: `|f(x) - y|` er minst inne i stykket.
        let touches = (1..PROBES).any(|i| {
            let m = along[i].abs();
            m.is_finite()
                && m > 0.0
                && m <= along[i - 1].abs()
                && m <= along[i + 1].abs()
                && along[i] * along[i - 1] > 0.0
                && along[i] * along[i + 1] > 0.0
        });
        if touches && spent.get() <= TOUCH_BUDGET {
            let along_side = |t: f64| h(side.at(t));
            let roots = roots_in_checked(&along_side, 0.0, 1.0, &|steps| {
                spent.set(spent.get() + steps);
                spent.get() > TOUCH_BUDGET
            });
            found.extend(roots.points.into_iter().map(|t| side.at(t)).filter(|p| on_graph(*p)));
        }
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
#[expect(
    clippy::float_cmp,
    reason = "punkter fra samme sampling har nøyaktig samme x og y der linjene møtes"
)]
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
        let mid = usize::midpoint(low, high);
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

    fn brute(lines: &[Vec<Point2>], others: &[Vec<Point2>]) -> Vec<Point2> {
        let mut found = Vec::new();
        for (a, b) in segments(lines) {
            let first = geom::segment(a, b);
            found.extend(
                segments(others)
                    .filter_map(|(c, d)| geom::linear_linear(first, geom::segment(c, d))),
            );
        }
        ordered(found)
    }

    #[test]
    fn blocks_give_the_same_crossings_as_checking_every_pair() {
        let wave = |f: fn(f64) -> f64, n: usize, step: f64| {
            vec![(0..n).map(|k| p(k as f64 * step, f(k as f64 * step * 1.3))).collect::<Vec<_>>()]
        };
        let a = wave(f64::sin, 700, 0.07);
        let b = wave(f64::cos, 900, 0.05);
        let fast = ordered(locus_locus(&a, &b));
        let slow = brute(&a, &b);
        assert!(fast.len() > 10, "{}", fast.len());
        assert_eq!(fast.len(), slow.len());
        for (u, v) in fast.iter().zip(&slow) {
            assert_eq!(u, v);
        }
        // Skjæring i et hjørne, og to grener.
        let corner = vec![vec![p(0.0, 0.0), p(1.0, 1.0)], vec![p(5.0, 5.0), p(6.0, 4.0)]];
        let other =
            vec![vec![p(0.0, 2.0), p(1.0, 1.0), p(2.0, 0.0)], vec![p(5.5, 0.0), p(5.5, 9.0)]];
        assert_eq!(ordered(locus_locus(&corner, &other)), brute(&corner, &other));
        assert_eq!(brute(&corner, &other).len(), 2);
    }

    #[test]
    fn a_pole_gives_no_crossing_and_a_touch_gives_one() {
        let (from, to) = (-10.0, 10.0);
        // 1/x mot y = -0.4x: fortegnet skifter ved x = 0, men kurvene møtes ikke.
        let pole = |x: f64| 1.0 / x;
        let across = vec![vec![p(-0.5, 0.2), p(0.5, -0.2)]];
        let hit = with_function(&across, &pole, from, to);
        assert!(hit.is_empty(), "{hit:?}");
        // Mens y = x møter 1/x i ±1: to stykker fra -2 til 2 med hjørne i origo.
        let diagonal = vec![vec![p(-2.0, -2.0), p(0.0, 0.0), p(2.0, 2.0)]];
        let hit = with_function(&diagonal, &pole, from, to);
        assert_eq!(hit.len(), 2, "{hit:?}");
        assert!((hit[0].x + 1.0).abs() < 1e-9 && (hit[1].x - 1.0).abs() < 1e-9, "{hit:?}");
        // x² mot y = 0: berøring i origo, med og uten hjørne der.
        let square = |x: f64| x * x;
        for line in [
            vec![vec![p(-1.0, 0.0), p(0.0, 0.0), p(1.0, 0.0)]],
            vec![vec![p(-1.0, 0.0), p(1.0, 0.0)]],
            vec![vec![p(-1.0, 0.0), p(0.3, 0.0), p(1.0, 0.0)]],
        ] {
            let hit = with_function(&line, &square, from, to);
            assert_eq!(hit.len(), 1, "{line:?}: {hit:?}");
            assert!(hit[0].x.abs() < 1e-6 && hit[0].y.abs() < 1e-12, "{hit:?}");
        }
        // Ligger rett under parabelen berører den ingenting.
        let below = vec![vec![p(-1.0, -0.5), p(1.0, -0.5)]];
        assert!(with_function(&below, &square, from, to).is_empty());
        // Vanlig krysning gjennom et stykke er uendret.
        let crossing = vec![vec![p(0.0, 1.0), p(3.0, 4.0)]];
        let hit = with_function(&crossing, &square, from, to);
        assert_eq!(hit.len(), 1);
        assert!((hit[0].x - f64::midpoint(1.0, 5.0_f64.sqrt())).abs() < 1e-9, "{hit:?}");
    }
}
