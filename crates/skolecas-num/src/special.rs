//! Spesialfunksjoner til sannsynlighetsfordelingene: ln Γ, regulariserte ufullstendige gamma- og
//! betafunksjoner (rekke og kjedebrøk) og feilfunksjonen.

const ITERATIONS: usize = 100_000;
const TINY: f64 = 1e-300;

/// ln Γ(x) for `x > 0`.
pub(crate) fn ln_gamma(x: f64) -> f64 {
    if x < 10.0 {
        // `gamma` er nøyaktig for små argumenter og kan ikke flyte over her.
        return skolecas_expr::gamma(x).ln();
    }
    // Stirlings rekke.
    let r = 1.0 / (x * x);
    let tail =
        (1.0 / 12.0 - r * (1.0 / 360.0 - r * (1.0 / 1260.0 - r * (1.0 / 1680.0 - r / 1188.0)))) / x;
    (x - 0.5) * x.ln() - x + 0.5 * (2.0 * std::f64::consts::PI).ln() + tail
}

/// ln(n over k).
pub(crate) fn ln_choose(n: u64, k: u64) -> f64 {
    if k == 0 || k == n {
        return 0.0;
    }
    ln_gamma(n as f64 + 1.0) - ln_gamma(k as f64 + 1.0) - ln_gamma((n - k) as f64 + 1.0)
}

/// De regulariserte ufullstendige gammafunksjonene `(P(a, x), Q(a, x))`, `a > 0`, `x ≥ 0`.
pub(crate) fn gamma_pq(a: f64, x: f64) -> (f64, f64) {
    if x <= 0.0 {
        return (0.0, 1.0);
    }
    if x == f64::INFINITY {
        return (1.0, 0.0);
    }
    let front = (a * x.ln() - x - ln_gamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut total) = (1.0 / a, 1.0 / a);
        for n in 1..ITERATIONS {
            term *= x / (a + n as f64);
            total += term;
            if term.abs() <= total.abs() * f64::EPSILON {
                break;
            }
        }
        let p = (total * front).min(1.0);
        (p, 1.0 - p)
    } else {
        let h = continued_fraction(x + 1.0 - a, |i| {
            let i = i as f64;
            (-i * (i - a), x + 1.0 - a + 2.0 * i)
        });
        let q = (front * h).min(1.0);
        (1.0 - q, q)
    }
}

/// `1/(b0 + a1/(b1 + a2/(b2 + …)))` etter Lentz' metode; `term(i)` gir `(a_i, b_i)`.
fn continued_fraction(b0: f64, term: impl Fn(usize) -> (f64, f64)) -> f64 {
    let guard = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / guard(b0);
    let mut h = d;
    for i in 1..ITERATIONS {
        let (a, b) = term(i);
        d = 1.0 / guard(b + a * d);
        c = guard(b + a / c);
        let step = c * d;
        h *= step;
        if (step - 1.0).abs() <= 2.0 * f64::EPSILON {
            break;
        }
    }
    h
}

/// Den regulariserte ufullstendige betafunksjonen `I_x(a, b)`. `y` må være `1 − x`; den gis
/// separat så den kan regnes ut uten kansellering.
pub(crate) fn beta_i(a: f64, b: f64, x: f64, y: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if y <= 0.0 {
        return 1.0;
    }
    let front = (a * x.ln() + b * y.ln() + ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b)).exp();
    let value = if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(a, b, x) / a
    } else {
        1.0 - front * beta_fraction(b, a, y) / b
    };
    value.clamp(0.0, 1.0)
}

fn beta_fraction(a: f64, b: f64, x: f64) -> f64 {
    continued_fraction(1.0, |i| {
        let m = (i / 2) as f64;
        let d = if i % 2 == 1 {
            -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))
        } else {
            m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m))
        };
        (d, 1.0)
    })
}

/// Feilfunksjonen.
pub fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    gamma_pq(0.5, x * x).0.copysign(x)
}

/// Komplementær feilfunksjon `1 − erf(x)`, med full relativ nøyaktighet i halen.
pub fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let (p, q) = gamma_pq(0.5, x * x);
    if x >= 0.0 { q } else { 1.0 + p }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    #[test]
    fn log_gamma() {
        rel(ln_gamma(5.0), 24f64.ln(), 1e-15);
        rel(ln_gamma(0.5), std::f64::consts::PI.sqrt().ln(), 1e-13);
        // ln(100!)
        rel(ln_gamma(101.0), 363.739_375_555_563_5, 1e-15);
        // Rekursjonen over skjøten.
        rel(ln_gamma(10.5), ln_gamma(9.5) + 9.5f64.ln(), 1e-14);
        rel(ln_gamma(1001.0) - ln_gamma(1000.0), 1000f64.ln(), 1e-11);
    }

    #[test]
    fn error_function() {
        rel(erf(0.5), 0.520_499_877_813_046_5, 1e-14);
        rel(erf(1.0), 0.842_700_792_949_714_9, 1e-14);
        rel(erf(-2.0), -0.995_322_265_018_952_7, 1e-14);
        rel(erfc(3.0), 2.209_049_699_858_544e-5, 1e-13);
        rel(erfc(5.0), 1.537_459_794_428_035e-12, 1e-13);
        rel(erfc(10.0), 2.088_487_583_762_545e-45, 1e-12);
        assert_eq!(erf(0.0), 0.0);
        assert_eq!(erf(f64::INFINITY), 1.0);
        assert_eq!(erfc(f64::NEG_INFINITY), 2.0);
    }

    #[test]
    fn incomplete_beta() {
        // I_x(2, 3) = 6x² − 8x³ + 3x⁴.
        for x in [0.1_f64, 0.4, 0.7, 0.95] {
            rel(
                beta_i(2.0, 3.0, x, 1.0 - x),
                6.0 * x * x - 8.0 * x.powi(3) + 3.0 * x.powi(4),
                1e-13,
            );
        }
    }
}
