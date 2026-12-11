//! Funksjoner som er null på et helt stykke av et intervall (`abs(x) − x`, `floor(x)`). Der finnes
//! det ingen liste over nullpunkter, og et søk etter enkeltpunkter finner enten ingen eller noen
//! tilfeldige.
//!
//! Prøver med verdien null er ikke nok (`e^(−x^2)` underflyter langt ute). Funksjoner med knekk
//! eller sprang skrives derfor ut slik de er på stykket, og resultatet må forenkle til null.

use crate::constraint::Constraint;
use crate::funcs;
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::simplify::simplify;

/// Antall deler intervallet prøves i.
const PARTS: u32 = 2000;
/// Så små verdier kan være null.
const NEARLY_ZERO: f64 = 1e-12;

fn piecewise(name: &str) -> bool {
    matches!(name, "abs" | "min" | "max") || (funcs::has_jumps(name) && name != "If")
}

/// Verdiene til `g` i punktene, når alle er endelige.
fn values(g: &Node, var: &str, at: &[f64]) -> Option<Vec<f64>> {
    let fun = Fun::new(g, var).ok()?;
    at.iter().map(|x| Some(fun.at(*x)).filter(|v| v.is_finite())).collect()
}

fn vanishes(g: &Node) -> bool {
    simplify(g).is_ok_and(|g| g.is_zero())
}

/// `g` skrevet uten knekk og sprang, slik den er i alle punktene `at`. `None` når punktene ikke
/// ligger på samme gren.
#[expect(
    clippy::float_cmp,
    reason = "floor og round gir hele tall; alle verdiene må være det samme tallet"
)]
fn resolve(g: &Node, var: &str, at: &[f64]) -> Option<Node> {
    if !g.depends_on(var) {
        return Some(g.clone());
    }
    let Node::Func(name, args) = g else {
        let mut lost = false;
        let out = g.map(&mut |c| {
            resolve(c, var, at).unwrap_or_else(|| {
                lost = true;
                c.clone()
            })
        });
        return (!lost).then_some(out);
    };
    let inner: Vec<Node> = args.iter().map(|a| resolve(a, var, at)).collect::<Option<_>>()?;
    if !piecewise(name) {
        return Some(node::func(name, inner));
    }
    let sampled: Vec<Vec<f64>> = args.iter().map(|a| values(a, var, at)).collect::<Option<_>>()?;
    // Et argument som er null i flyttall, kan være en bitte liten verdi med et fortegn.
    let exact_zeros = |i: usize| !sampled[i].contains(&0.0) || vanishes(&inner[i]);
    match (name.as_str(), inner.as_slice()) {
        ("abs", [u]) => {
            if !exact_zeros(0) {
                None
            } else if sampled[0].iter().all(|v| *v >= 0.0) {
                Some(u.clone())
            } else {
                sampled[0].iter().all(|v| *v <= 0.0).then(|| node::neg(u.clone()))
            }
        }
        ("sign", [u]) => {
            let v = &sampled[0];
            if v.iter().all(|v| *v > 0.0) {
                Some(node::n(1))
            } else if v.iter().all(|v| *v < 0.0) {
                Some(node::n(-1))
            } else {
                (v.iter().all(|v| *v == 0.0) && vanishes(u)).then(|| node::n(0))
            }
        }
        ("floor" | "ceil" | "round", [_]) => {
            let whole = values(&node::func(name, args.clone()), var, at)?;
            let first = *whole.first()?;
            (exact_zeros(0) && whole.iter().all(|v| *v == first) && first.abs() < 1e15)
                .then(|| node::n(first as i64))
        }
        ("mod", [u, m]) => {
            let quotient = node::func("floor", vec![node::div(args[0].clone(), args[1].clone())]);
            let whole = values(&quotient, var, at)?;
            let first = *whole.first()?;
            (exact_zeros(0) && whole.iter().all(|v| *v == first) && first.abs() < 1e15)
                .then(|| node::sub(u.clone(), node::mul(vec![node::n(first as i64), m.clone()])))
        }
        ("min" | "max", _) => {
            let larger = name == "max";
            let wins = |i: usize| {
                (0..inner.len()).all(|j| {
                    i == j
                        || (0..at.len()).all(|k| {
                            let (a, b) = (sampled[i][k], sampled[j][k]);
                            if larger { a > b } else { a < b }
                        })
                        || vanishes(&node::sub(inner[i].clone(), inner[j].clone()))
                })
            };
            (0..inner.len()).find(|i| wins(*i)).map(|i| inner[i].clone())
        }
        _ => None,
    }
}

/// Grensen mellom `inside`, der `holds` gjelder, og `outside`, der den ikke gjør det.
#[expect(
    clippy::float_cmp,
    reason = "halveringen stopper når midtpunktet er et av endepunktene: ingen flere flyttall mellom"
)]
fn boundary(holds: &dyn Fn(f64) -> bool, mut inside: f64, mut outside: f64) -> f64 {
    for _ in 0..100 {
        let m = f64::midpoint(inside, outside);
        if m == inside || m == outside {
            break;
        }
        if holds(m) { inside = m } else { outside = m }
    }
    inside
}

/// Et stykke av `[a, b]` der `f` beviselig er null, så langt grenen rundt det rekker.
/// `conditions` er betingelsene fra uttrykket slik det ble skrevet.
pub(crate) fn zero_stretch(
    f: &Node,
    var: &str,
    conditions: &[Constraint],
    (a, b): (f64, f64),
) -> Option<(f64, f64)> {
    let broken = |n: &Node| matches!(n, Node::Func(name, _) if piecewise(name));
    if !(a.is_finite() && b.is_finite() && a < b) || !(f.any(&broken) || vanishes(f)) {
        return None;
    }
    let fun = Fun::new(f, var).ok()?;
    let arguments: Vec<(&Constraint, Fun)> = conditions
        .iter()
        .map(|c| Fun::new(c.argument(), var).map(|g| (c, g)))
        .collect::<Result<_, _>>()
        .ok()?;
    let nearly_zero =
        |x: f64| fun.at(x).abs() <= NEARLY_ZERO && arguments.iter().all(|(c, g)| c.admits(g.at(x)));
    let point = |i: u32| if i == PARTS { b } else { a + (b - a) * f64::from(i) / f64::from(PARTS) };
    let small: Vec<bool> = (0..=PARTS).map(|i| nearly_zero(point(i))).collect();
    let mut start = 0;
    while start <= PARTS {
        let mut end = start;
        while end <= PARTS && small[end as usize] {
            end += 1;
        }
        if end - start >= 3 {
            // Et langt strekk kan gå over flere grener; da er én av delene nok.
            for quarter in [2, 1, 3] {
                let middle = (start + (end - start - 3) * quarter / 4) + 1;
                let at = [point(middle - 1), point(middle), point(middle + 1)];
                let Some(branch) = resolve(f, var, &at).filter(vanishes) else { continue };
                let holds = |x: f64| {
                    nearly_zero(x) && resolve(f, var, &[at[1], x]).is_some_and(|g| g == branch)
                };
                let reach = |step: i64| {
                    let mut i = i64::from(middle);
                    while (0..=i64::from(PARTS)).contains(&(i + step)) {
                        let next = point((i + step) as u32);
                        if !holds(next) {
                            return boundary(&holds, point(i as u32), next);
                        }
                        i += step;
                    }
                    point(i as u32)
                };
                let tidy = |x: f64| {
                    if x.abs() <= 1e-12 * (b - a) { 0.0 } else { numeric::round_significant(x, 12) }
                };
                return Some((tidy(reach(-1)), tidy(reach(1))));
            }
        }
        start = end + 1;
    }
    None
}
