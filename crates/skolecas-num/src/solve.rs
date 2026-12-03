//! Numerisk derivasjon, nullpunkter, ekstremalpunkter og skjæringspunkter på et intervall.
//!
//! Alle søk skanner intervallet i minst [`SCAN`] like deler og forfiner kandidatene. Tyder
//! prøvene på at funksjonen svinger tettere enn det, deles intervallet finere, opptil
//! [`MAX_SCAN`] deler. Rekker ikke det, meldes søket som ufullstendig ([`roots_checked`]). To
//! nullpunkter eller ekstremalpunkter som ligger tett i en ellers rolig funksjon, kan likevel
//! bli oversett.

use serde::{Deserialize, Serialize};
use skolecas_expr::{BinaryOp, Env, Expr};

use crate::func::eval_at;

/// Antall deler et søkeintervall skannes i til å begynne med.
const SCAN: usize = 2000;
/// Flest deler et søkeintervall skannes i.
const MAX_SCAN: usize = SCAN * 64;
/// Færre deler enn dette per fortegnsskifte betyr at det kan ligge flere imellom.
const PARTS_PER_CHANGE: usize = 8;
/// Så små absoluttverdier overalt, med flere enn [`NOISE_CHANGES`] fortegnsskifter, er
/// avrundingsstøy.
const FLAT: f64 = 1e-12;
const NOISE_CHANGES: usize = 100;
/// Mindre verdier enn dette tett ved en null betyr at funksjonen har underflytet.
const UNDERFLOW: f64 = 1e-290;
/// Absolutt verdi som kan være ren avrundingsstøy i et uttrykk med ledd av moderat størrelse.
const NOISE: f64 = 1e-13;

/// Type ekstremalpunkt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Min,
    Max,
}

/// Femputtformelen for den deriverte med steglengde `h`.
fn five_point(f: &dyn Fn(f64) -> f64, x: f64, h: f64) -> f64 {
    (f(x - 2.0 * h) - 8.0 * f(x - h) + 8.0 * f(x + h) - f(x + 2.0 * h)) / (12.0 * h)
}

fn default_step(x: f64) -> f64 {
    // eps^(1/5) balanserer avkortings- og avrundingsfeil.
    7.4e-4 * x.abs().max(1.0)
}

/// Numerisk derivert av `expr` i `x` (femputtformel). NaN hvis funksjonen ikke er definert i
/// hele nabolaget `x ± 2h`, der `h ≈ 7·10⁻⁴·max(1, |x|)`.
pub fn derivative(expr: &Expr, var: &str, env: &dyn Env, x: f64) -> f64 {
    five_point(&|v| eval_at(expr, var, env, v), x, default_step(x))
}

/// Brents metode. `fa` og `fb` må ha motsatt fortegn.
fn brent(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64, mut fa: f64, mut fb: f64) -> f64 {
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..120 {
        if fb.signum() == fc.signum() {
            (c, fc) = (a, fa);
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, b, c) = (b, c, b);
            (fa, fb, fc) = (fb, fc, fb);
        }
        let tol = 2.0 * f64::EPSILON * b.abs() + 1e-300;
        let m = 0.5 * (c - b);
        if m.abs() <= tol || fb == 0.0 {
            return b;
        }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * m * s, 1.0 - s)
            } else {
                let (q, r) = (fa / fc, fb / fc);
                (
                    s * (2.0 * m * q * (q - r) - (b - a) * (r - 1.0)),
                    (q - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < (3.0 * m * q - (tol * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        } else {
            d = m;
            e = m;
        }
        (a, fa) = (b, fb);
        b += if d.abs() > tol { d } else { tol.copysign(m) };
        fb = f(b);
        if fb.is_nan() {
            return f64::NAN;
        }
    }
    b
}

/// Gylne snitt: punktet i `[a, b]` der `f` er minst.
fn golden_min(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    const R: f64 = 0.618_033_988_749_894_9;
    let mut c = b - R * (b - a);
    let mut d = a + R * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..90 {
        if c >= d {
            break;
        }
        if fc < fd || fd.is_nan() {
            (b, d, fd) = (d, c, fc);
            c = b - R * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + R * (b - a);
            fd = f(d);
        }
    }
    if fc < fd || fd.is_nan() { (c, fc) } else { (d, fd) }
}

/// Runder til et «pent» tall i nærheten når funksjonen ikke blir dårligere av det.
fn snap(x: f64, better: impl Fn(f64) -> bool) -> f64 {
    let rounded = (x * 1e8).round() / 1e8;
    if (rounded - x).abs() <= 1e-9 * x.abs().max(1.0) && better(rounded) {
        rounded + 0.0
    } else {
        x
    }
}

/// Prøvene av en funksjon over et intervall.
struct Scan {
    xs: Vec<f64>,
    ys: Vec<f64>,
    /// Alle endringer prøvene kan se, er med.
    complete: bool,
}

/// Skann `[a, b]` så fint at `changes` (antall skifter i en rekke verdier) ikke lenger endrer seg
/// når det prøves i ett punkt til inni hver del. Går det ikke, gis den første, grove skanningen
/// tilbake: finere prøver av noe som ikke kan skilles (eller bare er avrundingsstøy) gir bare
/// flere tilfeldige treff.
fn scan(f: &dyn Fn(f64) -> f64, a: f64, b: f64, changes: fn(&[f64]) -> usize) -> Scan {
    /// Hvor i delen det ekstra punktet ligger; skjevt, så det ikke faller i takt med funksjonen.
    const OFFSET: f64 = std::f64::consts::SQRT_2 - 1.0;
    let mut parts = SCAN;
    let mut first = None;
    loop {
        let xs = crate::linspace(a, b, parts + 1);
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let mut both = Vec::with_capacity(2 * parts + 1);
        for i in 0..parts {
            both.push(ys[i]);
            both.push(f(xs[i] + OFFSET * (xs[i + 1] - xs[i])));
        }
        both.push(ys[parts]);
        let (coarse, fine) = (changes(&ys), changes(&both));
        let dense = coarse.max(fine) * PARTS_PER_CHANGE > parts;
        if fine == coarse && !dense {
            return Scan { xs, ys, complete: true };
        }
        if parts >= MAX_SCAN {
            if fine == coarse && coarse * PARTS_PER_CHANGE / 2 <= parts {
                return Scan { xs, ys, complete: true };
            }
            let (xs, ys) = first.unwrap_or((xs, ys));
            return Scan { xs, ys, complete: false };
        }
        first.get_or_insert((xs, ys));
        parts *= 4;
    }
}

/// Antall fortegnsskifter mellom endelige verdier som ikke er null.
fn sign_changes(values: &[f64]) -> usize {
    let mut last = 0.0;
    let mut count = 0;
    for &v in values {
        if !v.is_finite() {
            last = 0.0;
        } else if v != 0.0 {
            count += usize::from(last != 0.0 && (v > 0.0) != (last > 0.0));
            last = v;
        }
    }
    count
}

/// Antall ganger verdiene snur mellom å stige og synke, utover avrundingsstøy.
fn turns(values: &[f64]) -> usize {
    let steps: Vec<f64> = values
        .windows(2)
        .map(|w| {
            let step = w[1] - w[0];
            if step.abs() <= 1e-13 * w[0].abs().max(1.0) { 0.0 } else { step }
        })
        .collect();
    sign_changes(&steps)
}

fn valid_interval(a: f64, b: f64) -> bool {
    a < b && (b - a).is_finite()
}

/// Nullpunktene i et intervall.
#[derive(Debug, Clone, PartialEq)]
pub struct Roots {
    /// Sortert stigende.
    pub points: Vec<f64>,
    /// `false` når funksjonen svinger tettere enn søket kan se, så det kan mangle nullpunkter.
    pub complete: bool,
}

/// Nullpunktene til `expr` i `[a, b]`, sortert. Se [`roots_checked`].
pub fn roots(expr: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Vec<f64> {
    roots_checked(expr, var, env, a, b).points
}

/// Nullpunktene til `expr` i `[a, b]`, og om søket kunne se alle.
///
/// Finner fortegnsskifter (Brent), tangeringsnullpunkter (minima for `|f|`) og nullpunkter på
/// kanten av definisjonsmengden (`sqrt(x - 1)`). Poler og sprang regnes ikke med, heller ikke
/// strekk der funksjonen bare er blitt for liten for et flyttall (`exp(-x^2)` langt ute). Er
/// funksjonen null på et helt delintervall, rapporteres bare ett punkt der; er den null overalt
/// (eller bare avrundingsstøy), ingen.
pub fn roots_checked(expr: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Roots {
    if !valid_interval(a, b) {
        return Roots { points: Vec::new(), complete: true };
    }
    roots_of(&|x| eval_at(expr, var, env, x), a, b)
}

pub(crate) fn roots_of(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Roots {
    let Scan { xs, ys, complete } = scan(f, a, b, sign_changes);
    let parts = ys.len() - 1;
    let noise =
        ys.iter().all(|y| !y.is_finite() || y.abs() < FLAT) && sign_changes(&ys) > NOISE_CHANGES;
    if noise || ys.iter().all(|&y| y == 0.0) {
        return Roots { points: Vec::new(), complete: true };
    }
    let mut found = Vec::new();

    // Eksakte nuller i prøvepunktene; sammenhengende strekk slås sammen.
    let mut i = 0;
    while i <= parts {
        if ys[i] == 0.0 {
            let start = i;
            while i < parts && ys[i + 1] == 0.0 {
                i += 1;
            }
            if is_root(f, &xs, &ys, start, i) {
                found.push(xs[(start + i) / 2]);
            }
        }
        i += 1;
    }

    for i in 0..parts {
        let (x0, x1, y0, y1) = (xs[i], xs[i + 1], ys[i], ys[i + 1]);
        match (y0.is_finite(), y1.is_finite()) {
            (true, true) if y0 != 0.0 && y1 != 0.0 && y0.signum() != y1.signum() => {
                found.extend(bracketed_root(f, x0, x1, y0, y1));
            }
            (true, false) => found.extend(edge_root(f, x0, x1)),
            (false, true) => found.extend(edge_root(f, x1, x0)),
            _ => {}
        }
    }

    // Tangering: lokale minima for |f| uten fortegnsskifte.
    for i in 1..parts {
        let (l, m, r) = (ys[i - 1], ys[i], ys[i + 1]);
        if !(l.is_finite() && m.is_finite() && r.is_finite()) || m == 0.0 || l == 0.0 || r == 0.0 {
            continue;
        }
        let same_sign = l.signum() == m.signum() && m.signum() == r.signum();
        let is_dip = m.abs() < l.abs() && m.abs() <= r.abs();
        let reaches = m.abs() <= 4.0 * (l - m).abs().max((r - m).abs());
        if same_sign && is_dip && reaches {
            found.extend(tangent_roots(f, xs[i - 1], xs[i + 1], l, r));
        }
    }

    // Endepunkter som er null innenfor avrundingsfeil, f.eks. sin(x) i π.
    for (x, y, inner) in [(xs[0], ys[0], xs[1]), (xs[parts], ys[parts], xs[parts - 1])] {
        if y.abs() > 1e-30 && zero_within_rounding(f, x, y, inner) {
            found.push(x);
        }
    }

    let mut found: Vec<f64> =
        found.into_iter().map(|x| snap(x, |r| f(r).abs() <= f(x).abs())).collect();
    found.sort_by(f64::total_cmp);
    found.dedup_by(|next, prev| (*next - *prev).abs() <= 1e-7 * prev.abs().max(1.0));
    Roots { points: found, complete }
}

/// Er verdien `y` i endepunktet `x` null innenfor avrundingsfeilen? `inner` er neste prøvepunkt.
fn zero_within_rounding(f: &dyn Fn(f64) -> f64, x: f64, y: f64, inner: f64) -> bool {
    // Et steg med Newtons metode flytter ikke x mer enn avrundingen av x selv.
    let step = 1e-7 * (inner - x);
    let slope = (f(x + step) - y) / step;
    y.abs() < 1e-8 && (y / slope).abs() <= 16.0 * f64::EPSILON * x.abs().max(1.0)
}

/// Er strekket `start..=end` av prøver med verdien null et nullpunkt, og ikke bare et sted der
/// funksjonen er blitt for liten for et flyttall?
fn is_root(f: &dyn Fn(f64) -> f64, xs: &[f64], ys: &[f64], start: usize, end: usize) -> bool {
    let before = start.checked_sub(1);
    let after = (end + 1 < ys.len()).then_some(end + 1);
    // Fortegnsskifte over strekket: funksjonen går gjennom null.
    if let (Some(l), Some(r)) = (before, after)
        && ys[l] * ys[r].signum() < 0.0
    {
        return true;
    }
    let neighbours = [before.map(|l| (l, start)), after.map(|r| (r, end))];
    neighbours.into_iter().flatten().any(|(outside, zero)| {
        if !ys[outside].is_finite() {
            return true;
        }
        // Halver mot kanten av nullområdet og se hvor små verdiene er der.
        let (mut some, mut none) = (xs[outside], xs[zero]);
        for _ in 0..60 {
            let middle = 0.5 * (some + none);
            if middle == some || middle == none {
                break;
            }
            if f(middle) == 0.0 {
                none = middle;
            } else {
                some = middle;
            }
        }
        // Et nullpunkt av høy orden gir også ørsmå verdier, men bare helt inntil ett punkt.
        let wide = start != end || (some - xs[zero]).abs() > 1e-3 * (xs[outside] - xs[zero]).abs();
        f(some).abs() >= UNDERFLOW || !wide
    })
}

/// Nullpunkt mellom to punkter med motsatt fortegn, hvis det ikke er en pol eller et sprang.
fn bracketed_root(f: &dyn Fn(f64) -> f64, x0: f64, x1: f64, y0: f64, y1: f64) -> Option<f64> {
    let x = brent(f, x0, x1, y0, y1);
    let y = f(x).abs();
    (y <= 1e-9 || y <= 1e-3 * y0.abs().min(y1.abs())).then_some(x)
}

/// Nullpunkt på kanten av definisjonsmengden, mellom `good` (definert) og `bad` (udefinert).
fn edge_root(f: &dyn Fn(f64) -> f64, mut good: f64, mut bad: f64) -> Option<f64> {
    let start = f(good);
    for _ in 0..80 {
        let m = 0.5 * (good + bad);
        if m == good || m == bad {
            break;
        }
        if f(m).is_finite() {
            good = m;
        } else {
            bad = m;
        }
    }
    let y = f(good).abs();
    (start != 0.0 && y < 1e-6 && y <= 1e-3 * start.abs()).then_some(good)
}

fn tangent_roots(f: &dyn Fn(f64) -> f64, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<f64> {
    let sign = y0.signum();
    let g = |x: f64| sign * f(x);
    let (x, value) = golden_min(&g, x0, x1);
    if value < 0.0 {
        // To nullpunkter tett sammen.
        let y = f(x);
        return [bracketed_root(f, x0, x, y0, y), bracketed_root(f, x, x1, y, y1)]
            .into_iter()
            .flatten()
            .collect();
    }
    let scale = y0.abs().max(y1.abs());
    // Zoomet langt inn er naboverdiene så små at minsteverdien bare er avrundingsstøy.
    let noise = value <= NOISE && value <= 0.1 * scale;
    if value.is_nan() || (value > 1e-10 * scale.min(1.0) && !noise) {
        return Vec::new();
    }
    vec![stationary_point(f, x, x0, x1).filter(|&s| f(s).abs() <= value).unwrap_or(x)]
}

/// Forfiner et glatt ekstremalpunkt nær `x` ved å finne nullpunktet til den deriverte.
fn stationary_point(f: &dyn Fn(f64) -> f64, x: f64, x0: f64, x1: f64) -> Option<f64> {
    let width = x1 - x0;
    let h = default_step(x).min(0.1 * width);
    let d = |v: f64| five_point(f, v, h);
    let r = 0.01 * width;
    let (lo, hi) = ((x - r).max(x0), (x + r).min(x1));
    let (dlo, dhi) = (d(lo), d(hi));
    if !(dlo.is_finite() && dhi.is_finite()) || dlo == 0.0 || dhi == 0.0 {
        return None;
    }
    if dlo.signum() == dhi.signum() {
        return None;
    }
    let s = brent(&d, lo, hi, dlo, dhi);
    s.is_finite().then_some(s)
}

/// Ekstremalpunktene i et intervall.
#[derive(Debug, Clone, PartialEq)]
pub struct Extrema {
    /// `(x, y, type)`, sortert etter `x`.
    pub points: Vec<(f64, f64, Kind)>,
    /// `false` når funksjonen svinger tettere enn søket kan se, så det kan mangle punkter.
    pub complete: bool,
}

/// Lokale ekstremalpunkter `(x, y, type)` i det indre av `[a, b]`. Se [`extrema_checked`].
pub fn extrema(expr: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Vec<(f64, f64, Kind)> {
    extrema_checked(expr, var, env, a, b).points
}

/// Lokale ekstremalpunkter i det indre av `[a, b]`, sortert etter `x`, og om søket kunne se alle.
///
/// Endepunkter (også kanten av definisjonsmengden), poler, sprang og flate platåer regnes ikke med.
pub fn extrema_checked(expr: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Extrema {
    if !valid_interval(a, b) {
        return Extrema { points: Vec::new(), complete: true };
    }
    let f = |x: f64| eval_at(expr, var, env, x);
    let Scan { xs, ys, complete } = scan(&f, a, b, turns);
    let parts = ys.len() - 1;
    let mut out: Vec<(f64, f64, Kind)> = Vec::new();
    for i in 1..parts {
        // To like prøveverdier kan ligge symmetrisk om toppen; lengre like strekk er platåer.
        let j = if ys[i + 1] == ys[i] && i + 2 <= parts { i + 1 } else { i };
        let (l, m, r) = (ys[i - 1], ys[i], ys[j + 1]);
        if !(l.is_finite() && m.is_finite() && r.is_finite()) {
            continue;
        }
        let kind = if m > l && m > r {
            Kind::Max
        } else if m < l && m < r {
            Kind::Min
        } else {
            continue;
        };
        let spread = (m - l).abs().max((m - r).abs());
        if spread <= 1e-13 * m.abs().max(1.0) {
            continue; // avrundingsstøy
        }
        let sign = if kind == Kind::Max { -1.0 } else { 1.0 };
        let g = |x: f64| sign * f(x);
        let (x0, x1) = (xs[i - 1], xs[j + 1]);
        let (mut x, value) = golden_min(&g, x0, x1);
        if let Some(s) = stationary_point(&f, x, x0, x1)
            && g(s) <= value + 1e-14 * value.abs().max(1.0)
        {
            x = s;
        }
        let x = snap(x, |v| g(v) <= g(x) + 1e-15 * g(x).abs().max(1.0));
        let y = f(x);
        // Ved en pol eller et sprang er funksjonen ikke kontinuerlig i det funne punktet.
        let delta = 1e-6 * (x1 - x0);
        let continuous = [x - delta, x + delta].iter().all(|&v| (f(v) - y).abs() <= 1e-2 * spread);
        if y.is_finite() && continuous && x > x0 && x < x1 {
            out.push((x, y, kind));
        }
    }
    out.dedup_by(|next, prev| {
        next.2 == prev.2 && (next.0 - prev.0).abs() <= (b - a) / parts as f64
    });
    Extrema { points: out, complete }
}

/// Skjæringspunktene `(x, y)` mellom grafene til `f` og `g` i `[a, b]`, også tangeringspunkter.
/// Sammenfallende grafer gir en tom liste.
pub fn intersections(
    f: &Expr,
    g: &Expr,
    var: &str,
    env: &dyn Env,
    a: f64,
    b: f64,
) -> Vec<(f64, f64)> {
    let difference = Expr::binary(BinaryOp::Sub, f.clone(), g.clone());
    roots(&difference, var, env, a, b)
        .into_iter()
        .map(|x| (x, eval_at(f, var, env, x)))
        .filter(|p| p.1.is_finite())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI};

    use skolecas_expr::{EmptyEnv, parse};

    use super::*;

    fn r(s: &str, a: f64, b: f64) -> Vec<f64> {
        roots(&parse(s).unwrap(), "x", &EmptyEnv, a, b)
    }

    fn ex(s: &str, a: f64, b: f64) -> Vec<(f64, f64, Kind)> {
        extrema(&parse(s).unwrap(), "x", &EmptyEnv, a, b)
    }

    fn close(got: &[f64], want: &[f64], tol: f64) {
        assert_eq!(got.len(), want.len(), "{got:?} != {want:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= tol, "{got:?} != {want:?}");
        }
    }

    #[test]
    fn searches_say_when_they_cannot_see_everything() {
        let search = |s: &str| {
            let e = parse(s).unwrap();
            (
                roots_checked(&e, "x", &EmptyEnv, -1.0, 1.0).complete,
                extrema_checked(&e, "x", &EmptyEnv, -1.0, 1.0).complete,
            )
        };
        assert_eq!(search("sin(1/x)"), (false, false));
        assert_eq!(search("x^3 - x/2"), (true, true));
        assert_eq!(search("sin(x)^2 + cos(x)^2"), (true, true));
    }

    #[test]
    fn cubic_roots() {
        close(&r("x^3 - x", -5.0, 5.0), &[-1.0, 0.0, 1.0], 0.0);
        close(&r("x^3 - x", -5.0, 5.137), &[-1.0, 0.0, 1.0], 1e-12);
        close(&r("x^2 - 2", -3.0, 3.0), &[-(2f64.sqrt()), 2f64.sqrt()], 1e-14);
    }

    #[test]
    fn tangent_and_close_roots() {
        close(&r("(x - 1)^2", -3.0, 3.1), &[1.0], 1e-8);
        close(&r("(x - 0.3333)^4", -3.0, 3.1), &[0.3333], 1e-3);
        close(&r("(x - 1)(x - 1.0001)", -3.0, 3.1), &[1.0, 1.0001], 1e-10);
        close(&r("cos(x) + 1", 0.0, 7.0), &[PI], 1e-7);
        assert!(r("x^2 + 0.000001", -3.0, 3.1).is_empty());
        assert!(r("5", -3.0, 3.0).is_empty());
        assert!(r("0", -3.0, 3.0).is_empty());
    }

    #[test]
    fn expanded_tangent_roots_zoomed_in() {
        for (a, b) in [(0.5, 1.6), (0.9, 1.13), (0.999, 1.0013), (-30.0, 41.7)] {
            for s in ["x^2 - 2x + 1", "x^3 - 3x + 2"] {
                let got: Vec<f64> = r(s, a, b).into_iter().filter(|&x| x > 0.0).collect();
                close(&got, &[1.0], 1e-6);
            }
            let (f, g) = (parse("x^2").unwrap(), parse("2x - 1").unwrap());
            let p = intersections(&f, &g, "x", &EmptyEnv, a, b);
            assert!(p.len() == 1 && (p[0].0 - 1.0).abs() < 1e-6, "[{a}, {b}]: {p:?}");
        }
        for (a, b) in [(1.0, 2.1), (1.5, 1.6), (1.57, 1.5715)] {
            close(&r("sin(x) - 1", a, b), &[FRAC_PI_2], 1e-6);
        }
        // Irrasjonal rot: minsteverdien er ren avrundingsstøy.
        for half in [1e-1, 1.3e-2, 1.1e-3, 1.7e-4] {
            for c in [2f64, 3.0, 5.0, 7.0, 11.0, 13.0] {
                let root = c.sqrt();
                let s = format!("x^2 - 2sqrt({c})x + {c}");
                let got = r(&s, root - 0.83 * half, root + half);
                close(&got, &[root], 1e-6);
            }
        }
        // Små funksjonsverdier alene gir ikke nullpunkt.
        assert!(r("0.00000000000000000001(x^2 + 1)", -3.0, 3.1).is_empty());
        // Store ledd: avrundingsstøyen vokser med dem.
        close(&r("x^2 - 200x + 10000", 99.0, 101.3), &[100.0], 1e-5);
        assert!(r("x^2 - 2x + 1.000001", 0.9, 1.13).is_empty());
    }

    #[test]
    fn poles_and_jumps_are_not_roots() {
        assert!(r("1/x", -5.0, 5.1).is_empty());
        assert!(r("floor(x) + 0.5", -3.0, 3.1).is_empty());
        close(&r("tan(x)", -2.0, 4.0), &[0.0, PI], 1e-12);
    }

    #[test]
    fn endpoints_and_domain_edges() {
        close(&r("sin(x)", 0.0, PI), &[0.0, PI], 1e-12);
        close(&r("sqrt(x - 0.12345)", -3.0, 3.0), &[0.12345], 1e-10);
        assert!(r("ln(x)", -3.0, 0.5).is_empty());
        close(&r("ln(x)", -3.0, 3.0), &[1.0], 1e-12);
        close(&r("1000000000000(x - 0.7)", -3.0, 3.0), &[0.7], 1e-14);
        close(&r("cbrt(x - 0.7)", -3.0, 3.0), &[0.7], 1e-12);
    }

    #[test]
    fn polynomial_extrema() {
        let e = ex("x^3 - 3x", -5.0, 5.0);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0], (-1.0, 2.0, Kind::Max));
        assert_eq!(e[1], (1.0, -2.0, Kind::Min));
        let e = ex("(x - 0.1234567)^2 + 1", -4.0, 5.0);
        assert!((e[0].0 - 0.1234567).abs() < 1e-9 && e.len() == 1);
    }

    #[test]
    fn symmetric_samples_around_top() {
        // Toppen ligger midt mellom to prøvepunkter.
        let e = ex("-(x - 0.0025)^2", -5.0, 5.0);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!((e[0].0 - 0.0025).abs() < 1e-9);
    }

    #[test]
    fn kinks_poles_and_flat_functions() {
        let e = ex("abs(x - 0.31) + 0.5x", -3.0, 3.0);
        assert_eq!(e.len(), 1);
        assert!((e[0].0 - 0.31).abs() < 1e-7, "{e:?}");
        assert!(ex("tan(x)", -5.0, 5.0).is_empty());
        assert!(ex("1/x^2", -5.0, 5.1).is_empty());
        assert!(ex("x - floor(x)", -2.0, 2.0).is_empty());
        assert!(ex("floor(x)", -3.0, 3.0).is_empty());
        assert!(ex("sin(x)^2 + cos(x)^2", -3.0, 3.0).is_empty());
        assert!(ex("2x + 1", -3.0, 3.0).is_empty());
        let e = ex("sin(x)", 0.0, 2.0 * PI);
        assert_eq!(e.len(), 2);
        assert!((e[0].0 - FRAC_PI_2).abs() < 1e-9 && e[0].2 == Kind::Max);
    }

    #[test]
    fn graph_intersections() {
        let (f, g) = (parse("x^2").unwrap(), parse("x + 2").unwrap());
        let p = intersections(&f, &g, "x", &EmptyEnv, -5.0, 5.0);
        assert_eq!(p, vec![(-1.0, 1.0), (2.0, 4.0)]);
        // Tangering.
        let g = parse("2x - 1").unwrap();
        let p = intersections(&f, &g, "x", &EmptyEnv, -5.0, 5.3);
        assert_eq!(p.len(), 1);
        assert!((p[0].0 - 1.0).abs() < 1e-7);
        assert!(intersections(&f, &f, "x", &EmptyEnv, -5.0, 5.0).is_empty());
    }

    #[test]
    fn numeric_derivative() {
        let f = parse("sin(x)").unwrap();
        assert!((derivative(&f, "x", &EmptyEnv, 1.0) - 1f64.cos()).abs() < 1e-11);
        let f = parse("x^3").unwrap();
        assert!((derivative(&f, "x", &EmptyEnv, 100.0) - 30000.0).abs() < 1e-6);
    }
}
