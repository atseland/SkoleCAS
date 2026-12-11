//! Regresjon (minste kvadraters metode).
//!
//! Eksponential- og potensregresjon tilpasses lineært på logaritmisk skala (slik skoleverktøy
//! vanligvis gjør). `r_squared` regnes for alle modeller på de opprinnelige y-verdiene,
//! `1 − SSres/SStot`, så modellene kan sammenlignes. På log-skala kan verdien derfor avvike fra
//! andre verktøy, og den kan bli negativ for en dårlig modell.
//!
//! Ligger x-verdiene langt fra origo (årstall), skrives modellen rundt et punkt `x0` i dataene:
//! `a·b^(x − 2005)`, `Σ c_k·(x − 2010)^k`. Ganget ut ville koeffisientene blitt så store eller
//! små at funksjonen ikke lenger kunne regnes ut nøyaktig (eller i det hele tatt).
//!
//! Undermodulene: harmonisk regresjon (`sine`), modeller som er lineære i konstantene
//! (`linear_model`), Levenberg–Marquardt (`lm`) og ekte ikke-lineære minste kvadrater for
//! eksponential- og potensmodellen (`nonlinear`). De siste er ikke koblet til kommandoene ennå
//! (docs/regresjon.md, Q14).

use serde::Serialize;
use skolecas_expr::{BinaryOp, Constant, Expr, Message, Number, msg};

use crate::stats::sum;

mod linear_model;
mod lm;
mod nonlinear;
mod sine;

pub use linear_model::linear_model;
pub use nonlinear::{
    exponential_least_squares, natural_exponential_least_squares, power_least_squares,
};
pub use sine::sine_regression;

/// Høyeste polynomgrad.
const MAX_DEGREE: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegressionError {
    TooFewPoints,
    NotFinite,
    NotPositive,
    Degree,
    NoFit,
    /// En x-verdi er 0 i en modell med `x` i nevneren.
    ZeroX,
    /// Ingen sinuskurve passer dataene.
    NoSine,
    /// Konstantene i en egen modell kan ikke bestemmes hver for seg.
    Dependent,
}

impl RegressionError {
    pub fn message(&self) -> Message {
        match self {
            RegressionError::TooFewPoints => msg!("stats.tooFewPoints"),
            RegressionError::NotFinite => msg!("stats.notFinite"),
            RegressionError::NotPositive => msg!("stats.notPositive"),
            RegressionError::Degree => msg!("stats.degree"),
            RegressionError::NoFit => msg!("stats.noFit"),
            RegressionError::ZeroX => msg!("stats.zeroX"),
            RegressionError::NoSine => msg!("stats.noSine"),
            RegressionError::Dependent => msg!("stats.dependent"),
        }
    }
}

impl std::fmt::Display for RegressionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for RegressionError {}

/// Polynom med koeffisientene i stigende grad (`coefficients[k]` hører til `x^k`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Polynomial {
    pub coefficients: Vec<f64>,
    /// Sentrert og skalert form, `Σ d_k·((x − center)/scale)^k`; numerisk stabil ved evaluering.
    center: f64,
    scale: f64,
    scaled: Vec<f64>,
    /// Formen uttrykket skrives i, `Σ written_k·(x − x0)^k`. `x0` er 0 når den utgangede formen
    /// er nøyaktig nok.
    x0: f64,
    written: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Curve {
    /// `y = k·x`, gjennom origo.
    Proportional {
        k: f64,
    },
    /// `y = a·x + b`
    Linear {
        a: f64,
        b: f64,
    },
    /// `y = k/x`
    InverseProportional {
        k: f64,
    },
    Polynomial(Polynomial),
    /// `y = a·b^(x − x0)`. `x0` er 0 med mindre dataene ligger langt fra origo.
    Exponential {
        a: f64,
        b: f64,
        x0: f64,
    },
    /// `y = a·e^(k·(x − x0))`: samme kurve som [`Curve::Exponential`], skrevet med `e`.
    NaturalExponential {
        a: f64,
        k: f64,
        x0: f64,
    },
    /// `y = a·(x/x0)^b`. `x0` er 1 med mindre `a·x^b` ville fått en uleselig `a`.
    Power {
        a: f64,
        b: f64,
        x0: f64,
    },
    /// `y = a + b·ln x`
    Logarithmic {
        a: f64,
        b: f64,
    },
    /// `y = c / (1 + a·e^(−b·(x − x0)))`. `midpoint` er x-verdien der y = c/2. `x0` er 0 med
    /// mindre dataene ligger langt fra origo.
    Logistic {
        c: f64,
        a: f64,
        b: f64,
        midpoint: f64,
        x0: f64,
    },
    /// `y = a·sin(b·x + c) + d` med `a > 0`, `b > 0` og `−π < c ≤ π`.
    Sine {
        a: f64,
        b: f64,
        c: f64,
        d: f64,
    },
}

impl Curve {
    pub fn predict(&self, x: f64) -> f64 {
        match self {
            Curve::Proportional { k } => k * x,
            Curve::Linear { a, b } => a * x + b,
            Curve::InverseProportional { k } => k / x,
            Curve::Polynomial(p) => horner(&p.scaled, (x - p.center) / p.scale),
            Curve::Exponential { a, b, x0 } => a * b.powf(x - x0),
            Curve::NaturalExponential { a, k, x0 } => a * (k * (x - x0)).exp(),
            Curve::Sine { a, b, c, d } => a * (b * x + c).sin() + d,
            Curve::Power { a, b, x0 } => a * (x / x0).powf(*b),
            Curve::Logarithmic { a, b } => a + b * x.ln(),
            Curve::Logistic { c, b, midpoint, .. } => logistic(*c, *b, *midpoint, x),
        }
    }

    /// Modellen som uttrykk i `var`, til plotting og visning. `None` hvis en koeffisient ikke er
    /// endelig.
    #[expect(clippy::float_cmp, reason = "x0 = 1 gir et enklere uttrykk")]
    pub fn to_expr(&self, var: &str) -> Option<Expr> {
        let x = || Expr::symbol(var);
        let num = |v: f64| {
            let magnitude = Expr::Number(Number::decimal(v.abs())?);
            Some(if v < 0.0 { Expr::negate(magnitude) } else { magnitude })
        };
        let bin = Expr::binary;
        // `sum + v·factor`, med fortegnet i operatoren.
        let plus = |sum: Expr, v: f64, factor: Option<Expr>| {
            let op = if v < 0.0 { BinaryOp::Sub } else { BinaryOp::Add };
            let magnitude = num(v.abs())?;
            let term = match factor {
                Some(f) => bin(BinaryOp::Mul, magnitude, f),
                None => magnitude,
            };
            Some(bin(op, sum, term))
        };
        // `x − x0`.
        let shifted = |x0: f64| {
            if x0 == 0.0 { Some(x()) } else { plus(x(), -x0, None) }
        };
        // `a·f`. En `a` som er blitt 0 eller uendelig, gir ingen brukbar funksjon.
        let scaled = |a: f64, f: Expr| (a != 0.0).then_some(bin(BinaryOp::Mul, num(a)?, f));
        Some(match self {
            Curve::Proportional { k } => bin(BinaryOp::Mul, num(*k)?, x()),
            Curve::Linear { a, b } => plus(bin(BinaryOp::Mul, num(*a)?, x()), *b, None)?,
            Curve::InverseProportional { k } => bin(BinaryOp::Div, num(*k)?, x()),
            Curve::NaturalExponential { a, k, x0 } => {
                let exponent = bin(BinaryOp::Mul, num(*k)?, shifted(*x0)?);
                scaled(*a, bin(BinaryOp::Pow, Expr::Constant(Constant::E), exponent))?
            }
            Curve::Sine { a, b, c, d } => {
                let angle = plus(bin(BinaryOp::Mul, num(*b)?, x()), *c, None)?;
                let wave = bin(BinaryOp::Mul, num(*a)?, Expr::call("sin", vec![angle]));
                plus(wave, *d, None)?
            }
            Curve::Polynomial(p) => {
                let t = shifted(p.x0)?;
                let power = |k: usize| match k {
                    0 => None,
                    1 => Some(t.clone()),
                    _ => Some(bin(BinaryOp::Pow, t.clone(), Expr::int(k as i64))),
                };
                let mut terms = p.written.iter().enumerate().rev().filter(|(_, c)| **c != 0.0);
                let Some((k, &lead)) = terms.next() else {
                    return Some(Expr::int(0));
                };
                let mut out = match power(k) {
                    Some(f) => bin(BinaryOp::Mul, num(lead)?, f),
                    None => num(lead)?,
                };
                for (k, &c) in terms {
                    out = plus(out, c, power(k))?;
                }
                out
            }
            Curve::Exponential { a, b, x0 } => {
                scaled(*a, bin(BinaryOp::Pow, num(*b)?, shifted(*x0)?))?
            }
            Curve::Power { a, b, x0 } => {
                let base = if *x0 == 1.0 { x() } else { bin(BinaryOp::Div, x(), num(*x0)?) };
                scaled(*a, bin(BinaryOp::Pow, base, num(*b)?))?
            }
            Curve::Logarithmic { a, b } => plus(num(*a)?, *b, Some(Expr::call("ln", vec![x()])))?,
            Curve::Logistic { c, a, b, x0, .. } => {
                if *a == 0.0 {
                    return None;
                }
                let exponent = bin(BinaryOp::Mul, num(-*b)?, shifted(*x0)?);
                let growth = bin(BinaryOp::Pow, Expr::Constant(Constant::E), exponent);
                let denominator =
                    bin(BinaryOp::Add, Expr::int(1), bin(BinaryOp::Mul, num(*a)?, growth));
                bin(BinaryOp::Div, num(*c)?, denominator)
            }
        })
    }
}

/// Naturlig logaritme av den største verdien en koeffisient kan ha før den er uleselig.
const READABLE: f64 = 20.0;

/// Laveste og høyeste x-verdi.
fn x_range(points: &Points) -> (f64, f64) {
    points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)))
}

/// Ligger x-verdiene så langt fra origo at verdien i `x = 0` ikke sier noe om dem (årstall)?
fn far_from_origin(points: &Points) -> bool {
    let (lo, hi) = x_range(points);
    let reach = (hi - lo).max(100.0);
    lo > reach || hi < -reach
}

/// Et «pent» tall nær `v` på en skala `span` bred: helt tier-, ener- eller desimalsted.
fn round_near(v: f64, span: f64) -> f64 {
    if !(span > 0.0 && span.is_finite()) {
        return v;
    }
    let exponent = span.log10().floor() as i32;
    if exponent >= 0 {
        let unit = 10f64.powi(exponent);
        (v / unit).round() * unit
    } else {
        // Dele på en hel tierpotens gir det nærmeste flyttallet til desimaltallet.
        let parts = 10f64.powi(-exponent);
        (v * parts).round() / parts
    }
}

/// Startpunktet modellen skrives fra: den første x-verdien, rundet ned.
fn start_point(points: &Points) -> f64 {
    let (lo, hi) = x_range(points);
    if hi - lo >= 1.0 { lo.floor() } else { round_near(lo, hi - lo) }
}

/// En tilpasset modell.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fit {
    pub curve: Curve,
    /// Forklaringsgraden R². NaN når alle y-verdiene er like og modellen ikke treffer dem.
    pub r_squared: f64,
}

type Points = [(f64, f64)];

fn check(points: &Points, distinct_x: usize) -> Result<(), RegressionError> {
    if points.iter().any(|p| !(p.0.is_finite() && p.1.is_finite())) {
        return Err(RegressionError::NotFinite);
    }
    let mut xs: Vec<f64> = points.iter().map(|p| p.0).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    if xs.len() < distinct_x {
        return Err(RegressionError::TooFewPoints);
    }
    Ok(())
}

fn average(values: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = values.collect();
    sum(&v) / v.len() as f64
}

/// Forklaringsgraden `R² = 1 − SSres/SStot` for `predict` mot punktene. Er alle y-verdiene like,
/// er den 1 når `predict` treffer dem og ellers NaN. NaN også uten punkter.
pub fn r_squared(points: &Points, predict: impl Fn(f64) -> f64) -> f64 {
    if points.is_empty() {
        return f64::NAN;
    }
    let mean = average(points.iter().map(|p| p.1));
    let residual: f64 = points.iter().map(|p| (p.1 - predict(p.0)).powi(2)).sum();
    let total: f64 = points.iter().map(|p| (p.1 - mean).powi(2)).sum();
    let size: f64 = points.iter().map(|p| p.1 * p.1).sum();
    // Avvik på størrelse med avrundingen regnes som null.
    if total > 1e-28 * size {
        1.0 - residual / total
    } else if residual <= 1e-24 * size {
        1.0
    } else {
        f64::NAN
    }
}

fn fit(curve: Curve, points: &Points) -> Fit {
    let r_squared = r_squared(points, |x| curve.predict(x));
    Fit { curve, r_squared }
}

/// Rett linje `v = slope·(u − mu) + mv` gjennom punktene, som `(slope, mu, mv)`.
fn centered_line(points: &Points) -> (f64, f64, f64) {
    let mu = average(points.iter().map(|p| p.0));
    let mv = average(points.iter().map(|p| p.1));
    let sxy: f64 = points.iter().map(|p| (p.0 - mu) * (p.1 - mv)).sum();
    let sxx: f64 = points.iter().map(|p| (p.0 - mu).powi(2)).sum();
    (sxy / sxx, mu, mv)
}

/// Rett linje `v = slope·u + intercept` gjennom punktene.
fn line(points: &Points) -> (f64, f64) {
    let (slope, mu, mv) = centered_line(points);
    (slope, mv - slope * mu)
}

/// Lineær regresjon.
pub fn linear_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    let (a, b) = line(points);
    Ok(fit(Curve::Linear { a, b }, points))
}

/// Proporsjonal regresjon `y = k·x`, linjen gjennom origo: `k = Σxy/Σx²`. Krever minst én
/// x-verdi som ikke er 0.
pub fn proportional_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 1)?;
    let xx: f64 = points.iter().map(|p| p.0 * p.0).sum();
    if xx == 0.0 {
        return Err(RegressionError::TooFewPoints);
    }
    let xy: f64 = points.iter().map(|p| p.0 * p.1).sum();
    Ok(fit(Curve::Proportional { k: xy / xx }, points))
}

/// Omvendt proporsjonal regresjon `y = k/x`: `k = Σ(y/x)/Σ(1/x²)`. Krever at ingen x-verdi er 0.
pub fn inverse_proportional_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 1)?;
    if points.iter().any(|p| p.0 == 0.0) {
        return Err(RegressionError::ZeroX);
    }
    let yx: f64 = points.iter().map(|p| p.1 / p.0).sum();
    let xx: f64 = points.iter().map(|p| (p.0 * p.0).recip()).sum();
    Ok(fit(Curve::InverseProportional { k: yx / xx }, points))
}

fn horner(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, &k| acc * x + k)
}

/// Løser minste kvadraters problemet `min ‖Ax − b‖` med Householder-QR. `a` er kolonnevis.
fn least_squares(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let (n, m) = (a.len(), b.len());
    for k in 0..n {
        let norm = a[k][k..].iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm.is_nan() || norm <= 1e-12 {
            return None;
        }
        let alpha = -norm.copysign(a[k][k]);
        let mut v = a[k][k..].to_vec();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|x| x * x).sum();
        let reflect = |column: &mut [f64]| {
            let s = 2.0 * (k..m).map(|i| v[i - k] * column[i]).sum::<f64>() / vv;
            for i in k..m {
                column[i] -= s * v[i - k];
            }
        };
        for column in a.iter_mut().skip(k) {
            reflect(column);
        }
        reflect(&mut b);
    }
    let mut x = vec![0.0; n];
    for k in (0..n).rev() {
        let known: f64 = (k + 1..n).map(|j| a[j][k] * x[j]).sum();
        x[k] = (b[k] - known) / a[k][k];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Polynomregresjon av grad `degree` (0–12).
pub fn polynomial_regression(points: &Points, degree: usize) -> Result<Fit, RegressionError> {
    if degree > MAX_DEGREE {
        return Err(RegressionError::Degree);
    }
    check(points, degree + 1)?;
    let center = average(points.iter().map(|p| p.0));
    let spread = points.iter().map(|p| (p.0 - center).abs()).fold(0.0, f64::max);
    let scale = if spread > 0.0 { spread } else { 1.0 };
    let columns = (0..=degree)
        .map(|k| points.iter().map(|p| ((p.0 - center) / scale).powi(k as i32)).collect())
        .collect();
    let scaled = least_squares(columns, points.iter().map(|p| p.1).collect())
        .ok_or(RegressionError::NoFit)?;

    // Ganget ut i x, så lenge det er nøyaktig nok.
    let coefficients = expanded(&scaled, center, scale);
    let height = points.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
    // Så mye større enn y-verdiene leddene er før de opphever hverandre.
    let cancellation =
        points.iter().map(|p| horner_magnitude(&coefficients, p.0.abs())).fold(0.0, f64::max);
    let (x0, mut written) = if far_from_origin(points) || cancellation > 1e4 * height {
        let (lo, hi) = x_range(points);
        let x0 = round_near(center, hi - lo);
        (x0, expanded(&scaled, center - x0, scale))
    } else {
        (0.0, coefficients.clone())
    };
    // Ledd som bare er avrundingsrester, skrives ikke.
    let reach = points.iter().map(|p| (p.0 - x0).abs()).fold(0.0, f64::max);
    for (k, c) in written.iter_mut().enumerate() {
        if c.abs() * reach.powi(k as i32) <= 1e-12 * height {
            *c = 0.0;
        }
    }
    let polynomial = Polynomial { coefficients, center, scale, scaled, x0, written };
    Ok(fit(Curve::Polynomial(polynomial), points))
}

/// Koeffisientene i `t` for `Σ d_k·((t − shift)/scale)^k`, ganget ut med Horner.
fn expanded(d: &[f64], shift: f64, scale: f64) -> Vec<f64> {
    let degree = d.len() - 1;
    let mut coefficients = vec![0.0; degree + 1];
    for &d in d.iter().rev() {
        for k in (0..=degree).rev() {
            let lower = if k > 0 { coefficients[k - 1] } else { 0.0 };
            coefficients[k] = (lower - shift * coefficients[k]) / scale;
        }
        coefficients[0] += d;
    }
    coefficients
}

/// `Σ |c_k|·x^k`.
fn horner_magnitude(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, &k| acc * x + k.abs())
}

fn transformed(points: &Points, f: impl Fn((f64, f64)) -> (f64, f64)) -> Vec<(f64, f64)> {
    points.iter().map(|&p| f(p)).collect()
}

/// Linjen gjennom `(x, ln y)`: helningen og `ln a` i `x = x0` som funksjon av `x0`. Krever `y > 0`.
fn log_line(points: &Points) -> Result<(f64, impl Fn(f64) -> f64), RegressionError> {
    check(points, 2)?;
    if points.iter().any(|p| p.1 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let (slope, mx, my) = centered_line(&transformed(points, |(x, y)| (x, y.ln())));
    Ok((slope, move |x0: f64| my - slope * (mx - x0)))
}

/// Eksponentialregresjon `y = a·b^x`. Krever `y > 0`.
pub fn exponential_regression(points: &Points) -> Result<Fit, RegressionError> {
    let (slope, at) = log_line(points)?;
    Ok(fit(exponential_curve(points, at, slope), points))
}

/// Eksponentialregresjon på formen `y = a·e^(k·x)`: samme tilpasning som
/// [`exponential_regression`], med `k` lik helningen selv. Den går ikke veien om `b = e^k`, som
/// kan bli uendelig selv om kurven kan skrives (bratte kurver over korte intervaller).
pub fn natural_exponential_regression(points: &Points) -> Result<Fit, RegressionError> {
    let (k, at) = log_line(points)?;
    let (x0, ln_a) = exponential_start(points, at);
    Ok(fit(Curve::NaturalExponential { a: ln_a.exp(), k, x0 }, points))
}

/// Hvor en eksponentialkurve med `ln a` i `x = x0` gitt av `ln_a_at` skrives fra, og `ln a` der:
/// `x0` er 0 med mindre dataene ligger langt fra origo eller `a` ville blitt uleselig.
fn exponential_start(points: &Points, ln_a_at: impl Fn(f64) -> f64) -> (f64, f64) {
    let x0 = if far_from_origin(points) || ln_a_at(0.0).abs() > READABLE {
        start_point(points)
    } else {
        0.0
    };
    (x0, ln_a_at(x0))
}

/// Skrivemåten `a·b^(x − x0)` for en eksponentialkurve med `ln a` i `x = x0` gitt av `ln_a_at`
/// (se [`exponential_start`]).
fn exponential_curve(points: &Points, ln_a_at: impl Fn(f64) -> f64, ln_b: f64) -> Curve {
    let (x0, ln_a) = exponential_start(points, ln_a_at);
    Curve::Exponential { a: ln_a.exp(), b: ln_b.exp(), x0 }
}

/// Skrivemåten `a·(x/x0)^b` for en potenskurve med `ln a` i `x = x0` gitt av `ln_a_at`: `x0` er 1
/// med mindre `a` ville blitt uleselig.
fn power_curve(points: &Points, ln_a_at: impl Fn(f64) -> f64, b: f64) -> Curve {
    let mut x0 = 1.0;
    if ln_a_at(x0).abs() > READABLE {
        let (lo, _) = x_range(points);
        x0 = if lo >= 1.0 { lo.floor() } else { lo };
    }
    Curve::Power { a: ln_a_at(x0).exp(), b, x0 }
}

/// Potensregresjon `y = a·x^b`. Krever `x > 0` og `y > 0`.
pub fn power_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    if points.iter().any(|p| p.0 <= 0.0 || p.1 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let (slope, mu, my) = centered_line(&transformed(points, |(x, y)| (x.ln(), y.ln())));
    // ln a, verdien i `x0`.
    let at = |x0: f64| my - slope * (mu - x0.ln());
    Ok(fit(power_curve(points, at, slope), points))
}

/// Logaritmisk regresjon `y = a + b·ln x`. Krever `x > 0`.
pub fn logarithmic_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    if points.iter().any(|p| p.0 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let (b, a) = line(&transformed(points, |(x, y)| (x.ln(), y)));
    Ok(fit(Curve::Logarithmic { a, b }, points))
}

fn logistic(c: f64, b: f64, midpoint: f64, x: f64) -> f64 {
    c / (1.0 + (-b * (x - midpoint)).exp())
}

/// Levenberg–Marquardt for de logistiske parametrene `(c, b, midpoint)`.
fn logistic_fit(start: [f64; 3], points: &Points) -> ([f64; 3], f64) {
    lm::levenberg_marquardt(
        start,
        points,
        |p, x| logistic(p[0], p[1], p[2], x),
        |p, x| {
            let s = logistic(1.0, p[1], p[2], x);
            let slope = p[0] * s * (1.0 - s);
            [s, slope * (x - p[2]), -slope * p[1]]
        },
    )
}

/// Logistisk regresjon `y = c / (1 + a·e^(−b·(x − x0)))` med `c > 0`. Krever `y > 0` og minst
/// tre ulike x-verdier. Iterativ tilpasning; gir [`RegressionError::NoFit`] hvis den ikke finner
/// en kurve.
pub fn logistic_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 3)?;
    if points.iter().any(|p| p.1 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let top = points.iter().map(|p| p.1).fold(0.0, f64::max);
    let best = [1.01, 1.1, 1.5, 3.0]
        .iter()
        .filter_map(|factor| {
            // Startverdier fra linearisering: ln(c/y − 1) = −b(x − midpoint).
            let c = factor * top;
            let (slope, intercept) = line(&transformed(points, |(x, y)| (x, (c / y - 1.0).ln())));
            let start = [c, -slope, -intercept / slope];
            start.iter().all(|v| v.is_finite()).then(|| logistic_fit(start, points))
        })
        .filter(|(p, error)| error.is_finite() && p[0] > 0.0 && p.iter().all(|v| v.is_finite()))
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .ok_or(RegressionError::NoFit)?;
    let [c, b, midpoint] = best.0;
    // En «midte» langt utenfor dataene betyr at de ikke har noen S-form å bestemme c fra.
    let lo = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let hi = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    if c > 1e6 * top || (midpoint - f64::midpoint(lo, hi)).abs() > 20.0 * (hi - lo) {
        return Err(RegressionError::NoFit);
    }
    let x0 = if far_from_origin(points) || (b * midpoint).abs() > READABLE {
        start_point(points)
    } else {
        0.0
    };
    Ok(fit(Curve::Logistic { c, a: (b * (midpoint - x0)).exp(), b, midpoint, x0 }, points))
}

#[cfg(test)]
mod tests {
    use skolecas_expr::{EmptyEnv, to_text};

    use super::*;
    use crate::func::eval_at;

    fn data(xs: &[f64], f: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        xs.iter().map(|&x| (x, f(x))).collect()
    }

    const XS: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    /// Uttrykket gir samme verdier som modellen.
    fn expr_matches(f: &Fit) {
        let e = f.curve.to_expr("x").unwrap();
        for x in [0.5, 2.5, 7.0] {
            let (a, b) = (eval_at(&e, "x", &EmptyEnv, x), f.curve.predict(x));
            near(a, b, 1e-9 * b.abs().max(1.0));
        }
    }

    #[test]
    fn linear() {
        let f = linear_regression(&data(&XS, |x| 2.0 * x - 3.0)).unwrap();
        let Curve::Linear { a, b } = f.curve else { panic!() };
        near(a, 2.0, 1e-13);
        near(b, -3.0, 1e-12);
        near(f.r_squared, 1.0, 1e-14);
        expr_matches(&f);
        // Kjent datasett: y = 0,6x + 2,2 med R² = 0,6.
        let f = linear_regression(&[(1.0, 2.0), (2.0, 4.0), (3.0, 5.0), (4.0, 4.0), (5.0, 5.0)])
            .unwrap();
        let Curve::Linear { a, b } = f.curve else { panic!() };
        near(a, 0.6, 1e-14);
        near(b, 2.2, 1e-14);
        near(f.r_squared, 0.6, 1e-14);
    }

    #[test]
    fn proportional_and_inverse() {
        // y = 2,5x
        let f = proportional_regression(&data(&XS, |x| 2.5 * x)).unwrap();
        assert_eq!(f.curve, Curve::Proportional { k: 2.5 });
        near(f.r_squared, 1.0, 1e-14);
        expr_matches(&f);
        // k = Σxy/Σx² = (2 + 8 + 15)/(1 + 4 + 9) = 25/14
        let f = proportional_regression(&[(1.0, 2.0), (2.0, 4.0), (3.0, 5.0)]).unwrap();
        let Curve::Proportional { k } = f.curve else { panic!() };
        near(k, 25.0 / 14.0, 1e-15);
        // y = 12/x, også med negative x.
        let f = inverse_proportional_regression(&data(&[-3.0, -1.0, 1.0, 2.0, 4.0], |x| 12.0 / x))
            .unwrap();
        let Curve::InverseProportional { k } = f.curve else { panic!() };
        near(k, 12.0, 1e-13);
        near(f.r_squared, 1.0, 1e-14);
        expr_matches(&f);
        // k = Σ(y/x)/Σ(1/x²) = (6 + 1,5)/(1 + 1/4)
        let f = inverse_proportional_regression(&[(1.0, 6.0), (2.0, 3.0)]).unwrap();
        let Curve::InverseProportional { k } = f.curve else { panic!() };
        near(k, 6.0, 1e-15);
        let f = inverse_proportional_regression(&[(1.0, 5.0), (2.0, 4.0)]).unwrap();
        let Curve::InverseProportional { k } = f.curve else { panic!() };
        near(k, 7.0 / 1.25, 1e-15);
    }

    /// R² er sentrert (`1 − SSres/Σ(y − ȳ)²`) for alle modeller, også gjennom origo, og kan bli
    /// negativ når modellen treffer dårligere enn snittet.
    #[test]
    fn r_squared_is_centered_also_through_the_origin() {
        // y = x + 10: linjen gjennom origo bommer mye mer enn den vannrette linjen y = ȳ.
        let points = data(&[1.0, 2.0, 3.0, 4.0], |x| x + 10.0);
        let f = proportional_regression(&points).unwrap();
        let Curve::Proportional { k } = f.curve else { panic!() };
        let mean = 12.5;
        let sse: f64 = points.iter().map(|p| (p.1 - k * p.0).powi(2)).sum();
        let sst: f64 = points.iter().map(|p| (p.1 - mean).powi(2)).sum();
        near(f.r_squared, 1.0 - sse / sst, 1e-12);
        assert!(f.r_squared < 0.0, "{}", f.r_squared);
        // Gjennom origo med god tilpasning.
        let f = proportional_regression(&[(1.0, 2.1), (2.0, 3.9), (3.0, 6.2)]).unwrap();
        assert!(f.r_squared > 0.99 && f.r_squared < 1.0);
    }

    #[test]
    fn natural_exponential_is_the_same_curve() {
        let points = data(&XS, |x| 3.0 * (0.4 * x).exp());
        let f = natural_exponential_regression(&points).unwrap();
        let Curve::NaturalExponential { a, k, x0 } = f.curve else { panic!() };
        assert_eq!(x0, 0.0);
        near(a, 3.0, 1e-12);
        near(k, 0.4, 1e-13);
        expr_matches(&f);
        let both = exponential_regression(&points).unwrap();
        assert_eq!(f.r_squared, both.r_squared);
        // Årstall: skrevet rundt det første året.
        let years = data(&[2000.0, 2004.0, 2010.0], |x| 5.0 * (0.1 * (x - 2000.0)).exp());
        let f = natural_exponential_regression(&years).unwrap();
        let Curve::NaturalExponential { a, x0, .. } = f.curve else { panic!() };
        assert_eq!(x0, 2000.0);
        near(a, 5.0, 1e-9);
        // Bratt over et kort intervall: `b = e^k` blir uendelig, men `k` kan skrives.
        let steep = [(0.0, 1.0), (0.001, 10.0), (0.002, 100.0)];
        let f = natural_exponential_regression(&steep).unwrap();
        let Curve::NaturalExponential { a, k, .. } = f.curve else { panic!() };
        near(a, 1.0, 1e-9);
        near(k, 10f64.ln() * 1000.0, 1e-6);
        near(f.r_squared, 1.0, 1e-12);
    }

    #[test]
    fn polynomial() {
        let f = polynomial_regression(&data(&XS, |x| x * x * x - 2.0 * x + 5.0), 3).unwrap();
        let Curve::Polynomial(p) = &f.curve else { panic!() };
        for (got, want) in p.coefficients.iter().zip([5.0, -2.0, 0.0, 1.0]) {
            near(*got, want, 1e-10);
        }
        near(f.r_squared, 1.0, 1e-14);
        expr_matches(&f);
        // x-verdier langt fra origo, som årstall.
        let years = [2000.0, 2005.0, 2010.0, 2015.0, 2020.0];
        let f = polynomial_regression(&data(&years, |x| (x - 2010.0).powi(2) + 7.0), 2).unwrap();
        near(f.curve.predict(2012.0), 11.0, 1e-9);
        let f = polynomial_regression(&data(&XS, |_| 4.0), 0).unwrap();
        assert_eq!(f.r_squared, 1.0);
    }

    #[test]
    fn exponential_power_logarithmic() {
        let f = exponential_regression(&data(&XS, |x| 3.0 * 1.5f64.powf(x))).unwrap();
        let Curve::Exponential { a, b, x0 } = f.curve else { panic!() };
        assert_eq!(x0, 0.0);
        near(a, 3.0, 1e-12);
        near(b, 1.5, 1e-13);
        near(f.r_squared, 1.0, 1e-13);
        expr_matches(&f);
        let f = power_regression(&data(&XS, |x| 2.0 * x.powf(-0.5))).unwrap();
        let Curve::Power { a, b, x0 } = f.curve else { panic!() };
        assert_eq!(x0, 1.0);
        near(a, 2.0, 1e-13);
        near(b, -0.5, 1e-13);
        expr_matches(&f);
        let f = logarithmic_regression(&data(&XS, |x| 1.0 - 4.0 * x.ln())).unwrap();
        let Curve::Logarithmic { a, b } = f.curve else { panic!() };
        near(a, 1.0, 1e-13);
        near(b, -4.0, 1e-13);
        expr_matches(&f);
    }

    #[test]
    fn logistic_growth_and_decay() {
        let xs: Vec<f64> = (0..12).map(f64::from).collect();
        for rate in [0.9, -0.9] {
            let f = logistic_regression(&data(&xs, |x| 100.0 / (1.0 + (-rate * (x - 5.0)).exp())))
                .unwrap();
            let Curve::Logistic { c, b, midpoint, .. } = f.curve else { panic!() };
            near(c, 100.0, 1e-6);
            near(b, rate, 1e-8);
            near(midpoint, 5.0, 1e-7);
            near(f.r_squared, 1.0, 1e-12);
            expr_matches(&f);
        }
        // Med støy.
        let noisy: Vec<_> = data(&xs, |x| 50.0 / (1.0 + 20.0 * (-0.8 * x).exp()))
            .into_iter()
            .enumerate()
            .map(|(i, (x, y))| (x, y * if i % 2 == 0 { 1.03 } else { 0.97 }))
            .collect();
        assert!(logistic_regression(&noisy).unwrap().r_squared > 0.99);
    }

    #[test]
    fn errors() {
        assert_eq!(linear_regression(&[(1.0, 2.0)]), Err(RegressionError::TooFewPoints));
        assert_eq!(
            linear_regression(&[(1.0, 2.0), (1.0, 3.0)]),
            Err(RegressionError::TooFewPoints)
        );
        assert_eq!(
            linear_regression(&[(1.0, f64::NAN), (2.0, 3.0)]),
            Err(RegressionError::NotFinite)
        );
        assert_eq!(
            exponential_regression(&[(1.0, -2.0), (2.0, 3.0)]),
            Err(RegressionError::NotPositive)
        );
        assert_eq!(power_regression(&[(0.0, 2.0), (2.0, 3.0)]), Err(RegressionError::NotPositive));
        assert_eq!(
            logarithmic_regression(&[(-1.0, 2.0), (2.0, 3.0)]),
            Err(RegressionError::NotPositive)
        );
        assert_eq!(polynomial_regression(&[(1.0, 2.0)], 13), Err(RegressionError::Degree));
        assert_eq!(proportional_regression(&[(0.0, 2.0)]), Err(RegressionError::TooFewPoints));
        assert_eq!(proportional_regression(&[]), Err(RegressionError::TooFewPoints));
        assert_eq!(
            inverse_proportional_regression(&[(0.0, 2.0), (1.0, 3.0)]),
            Err(RegressionError::ZeroX)
        );
        assert_eq!(
            natural_exponential_regression(&[(1.0, 0.0), (2.0, 3.0)]),
            Err(RegressionError::NotPositive)
        );
        let text = to_text(
            &linear_regression(&[(0.0, -1.0), (1.0, -3.0)]).unwrap().curve.to_expr("x").unwrap(),
        );
        assert_eq!(text, "-2.0*x - 1.0");
    }
}
