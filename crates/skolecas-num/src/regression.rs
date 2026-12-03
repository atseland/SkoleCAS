//! Regresjon (minste kvadraters metode).
//!
//! Eksponential- og potensregresjon tilpasses lineært på logaritmisk skala (slik skoleverktøy
//! vanligvis gjør). `r_squared` regnes for alle modeller på de opprinnelige y-verdiene,
//! `1 − SSres/SStot`, så modellene kan sammenlignes. På log-skala kan verdien derfor avvike fra
//! andre verktøy, og den kan bli negativ for en dårlig modell.

use serde::Serialize;
use skolecas_expr::{BinaryOp, Constant, Expr, Number};

use crate::stats::sum;

/// Høyeste polynomgrad.
const MAX_DEGREE: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RegressionError {
    #[error("for få ulike x-verdier til denne modellen")]
    TooFewPoints,
    #[error("datapunktene må være endelige tall")]
    NotFinite,
    #[error("modellen krever positive verdier")]
    NotPositive,
    #[error("polynomgraden må være høyst 12")]
    Degree,
    #[error("klarte ikke å tilpasse modellen")]
    NoFit,
}

/// Polynom med koeffisientene i stigende grad (`coefficients[k]` hører til `x^k`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Polynomial {
    pub coefficients: Vec<f64>,
    /// Sentrert og skalert form, `Σ d_k·((x − center)/scale)^k`; numerisk stabil ved evaluering.
    center: f64,
    scale: f64,
    scaled: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Curve {
    /// `y = a·x + b`
    Linear {
        a: f64,
        b: f64,
    },
    Polynomial(Polynomial),
    /// `y = a·b^x`
    Exponential {
        a: f64,
        b: f64,
    },
    /// `y = a·x^b`
    Power {
        a: f64,
        b: f64,
    },
    /// `y = a + b·ln x`
    Logarithmic {
        a: f64,
        b: f64,
    },
    /// `y = c / (1 + a·e^(−b·x))`. `midpoint` er x-verdien der y = c/2.
    Logistic {
        c: f64,
        a: f64,
        b: f64,
        midpoint: f64,
    },
}

impl Curve {
    pub fn predict(&self, x: f64) -> f64 {
        match self {
            Curve::Linear { a, b } => a * x + b,
            Curve::Polynomial(p) => horner(&p.scaled, (x - p.center) / p.scale),
            Curve::Exponential { a, b } => a * b.powf(x),
            Curve::Power { a, b } => a * x.powf(*b),
            Curve::Logarithmic { a, b } => a + b * x.ln(),
            Curve::Logistic { c, b, midpoint, .. } => logistic(*c, *b, *midpoint, x),
        }
    }

    /// Modellen som uttrykk i `var`, til plotting og visning. `None` hvis en koeffisient ikke er
    /// endelig.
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
        Some(match self {
            Curve::Linear { a, b } => plus(bin(BinaryOp::Mul, num(*a)?, x()), *b, None)?,
            Curve::Polynomial(p) => {
                let power = |k: usize| match k {
                    0 => None,
                    1 => Some(x()),
                    _ => Some(bin(BinaryOp::Pow, x(), Expr::int(k as i64))),
                };
                let mut terms = p.coefficients.iter().enumerate().rev();
                let (k, &lead) = terms.next()?;
                let mut out = match power(k) {
                    Some(f) => bin(BinaryOp::Mul, num(lead)?, f),
                    None => num(lead)?,
                };
                for (k, &c) in terms {
                    out = plus(out, c, power(k))?;
                }
                out
            }
            Curve::Exponential { a, b } => {
                bin(BinaryOp::Mul, num(*a)?, bin(BinaryOp::Pow, num(*b)?, x()))
            }
            Curve::Power { a, b } => {
                bin(BinaryOp::Mul, num(*a)?, bin(BinaryOp::Pow, x(), num(*b)?))
            }
            Curve::Logarithmic { a, b } => plus(num(*a)?, *b, Some(Expr::call("ln", vec![x()])))?,
            Curve::Logistic { c, a, b, .. } => {
                let exponent = bin(BinaryOp::Mul, num(-*b)?, x());
                let growth = bin(BinaryOp::Pow, Expr::Constant(Constant::E), exponent);
                let denominator =
                    bin(BinaryOp::Add, Expr::int(1), bin(BinaryOp::Mul, num(*a)?, growth));
                bin(BinaryOp::Div, num(*c)?, denominator)
            }
        })
    }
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

/// Rett linje `v = slope·u + intercept` gjennom punktene.
fn line(points: &Points) -> (f64, f64) {
    let mu = average(points.iter().map(|p| p.0));
    let mv = average(points.iter().map(|p| p.1));
    let sxy: f64 = points.iter().map(|p| (p.0 - mu) * (p.1 - mv)).sum();
    let sxx: f64 = points.iter().map(|p| (p.0 - mu).powi(2)).sum();
    let slope = sxy / sxx;
    (slope, mv - slope * mu)
}

/// Lineær regresjon.
pub fn linear_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    let (a, b) = line(points);
    Ok(fit(Curve::Linear { a, b }, points))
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

    // Ganger ut (x − center)/scale med Horner på koeffisientlister.
    let mut coefficients = vec![0.0; degree + 1];
    for &d in scaled.iter().rev() {
        for k in (0..=degree).rev() {
            let lower = if k > 0 { coefficients[k - 1] } else { 0.0 };
            coefficients[k] = (lower - center * coefficients[k]) / scale;
        }
        coefficients[0] += d;
    }
    Ok(fit(Curve::Polynomial(Polynomial { coefficients, center, scale, scaled }), points))
}

fn transformed(points: &Points, f: impl Fn((f64, f64)) -> (f64, f64)) -> Vec<(f64, f64)> {
    points.iter().map(|&p| f(p)).collect()
}

/// Eksponentialregresjon `y = a·b^x`. Krever `y > 0`.
pub fn exponential_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    if points.iter().any(|p| p.1 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let (slope, intercept) = line(&transformed(points, |(x, y)| (x, y.ln())));
    Ok(fit(Curve::Exponential { a: intercept.exp(), b: slope.exp() }, points))
}

/// Potensregresjon `y = a·x^b`. Krever `x > 0` og `y > 0`.
pub fn power_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 2)?;
    if points.iter().any(|p| p.0 <= 0.0 || p.1 <= 0.0) {
        return Err(RegressionError::NotPositive);
    }
    let (slope, intercept) = line(&transformed(points, |(x, y)| (x.ln(), y.ln())));
    Ok(fit(Curve::Power { a: intercept.exp(), b: slope }, points))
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

fn squared_error(p: [f64; 3], points: &Points) -> f64 {
    points.iter().map(|q| (q.1 - logistic(p[0], p[1], p[2], q.0)).powi(2)).sum()
}

/// Levenberg–Marquardt for parametrene `(c, b, midpoint)`.
fn levenberg_marquardt(mut p: [f64; 3], points: &Points) -> ([f64; 3], f64) {
    let mut error = squared_error(p, points);
    let mut damping = 1e-3_f64;
    for _ in 0..200 {
        let jacobian: Vec<[f64; 3]> = points
            .iter()
            .map(|q| {
                let s = logistic(1.0, p[1], p[2], q.0);
                let slope = p[0] * s * (1.0 - s);
                [s, slope * (q.0 - p[2]), -slope * p[1]]
            })
            .collect();
        let norms: [f64; 3] = std::array::from_fn(|k| {
            jacobian.iter().map(|row| row[k] * row[k]).sum::<f64>().sqrt().max(1e-12)
        });
        let rows = points.len();
        // Det dempede systemet løses som et utvidet minste kvadraters problem.
        let columns = (0..3)
            .map(|k| {
                let mut column: Vec<f64> = jacobian.iter().map(|row| row[k] / norms[k]).collect();
                column.extend((0..3).map(|j| if j == k { damping.sqrt() } else { 0.0 }));
                column
            })
            .collect();
        let mut target: Vec<f64> =
            points.iter().map(|q| q.1 - logistic(p[0], p[1], p[2], q.0)).collect();
        target.resize(rows + 3, 0.0);
        let Some(step) = least_squares(columns, target) else { break };
        let next: [f64; 3] = std::array::from_fn(|k| p[k] + step[k] / norms[k]);
        let next_error = squared_error(next, points);
        if next_error < error {
            let gain = error - next_error;
            (p, error) = (next, next_error);
            damping = (damping * 0.3).max(1e-12);
            if gain <= 1e-15 * error {
                break;
            }
        } else {
            damping *= 8.0;
            if damping > 1e12 {
                break;
            }
        }
    }
    (p, error)
}

/// Logistisk regresjon `y = c / (1 + a·e^(−b·x))` med `c > 0`. Krever `y > 0` og minst tre ulike
/// x-verdier. Iterativ tilpasning; gir [`RegressionError::NoFit`] hvis den ikke finner en kurve.
/// `a` kan bli uendelig når x-verdiene ligger langt fra origo; bruk da `midpoint`.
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
            start.iter().all(|v| v.is_finite()).then(|| levenberg_marquardt(start, points))
        })
        .filter(|(p, error)| error.is_finite() && p[0] > 0.0 && p.iter().all(|v| v.is_finite()))
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .ok_or(RegressionError::NoFit)?;
    let [c, b, midpoint] = best.0;
    // En «midte» langt utenfor dataene betyr at de ikke har noen S-form å bestemme c fra.
    let lo = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let hi = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    if c > 1e6 * top || (midpoint - 0.5 * (lo + hi)).abs() > 20.0 * (hi - lo) {
        return Err(RegressionError::NoFit);
    }
    Ok(fit(Curve::Logistic { c, a: (b * midpoint).exp(), b, midpoint }, points))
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
        let Curve::Exponential { a, b } = f.curve else { panic!() };
        near(a, 3.0, 1e-12);
        near(b, 1.5, 1e-13);
        near(f.r_squared, 1.0, 1e-13);
        expr_matches(&f);
        let f = power_regression(&data(&XS, |x| 2.0 * x.powf(-0.5))).unwrap();
        let Curve::Power { a, b } = f.curve else { panic!() };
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
        let text = to_text(
            &linear_regression(&[(0.0, -1.0), (1.0, -3.0)]).unwrap().curve.to_expr("x").unwrap(),
        );
        assert_eq!(text, "-2.0*x - 1.0");
    }
}
