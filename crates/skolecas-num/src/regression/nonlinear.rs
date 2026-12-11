//! Ekte ikke-lineære minste kvadrater for eksponential- og potensmodellen: konstantene som gjør
//! summen av kvadrerte avvik i y minst, ikke i ln y.
//!
//! Kommandoene bruker log-tilpasningen, slik fasiter i skolen trolig er laget (docs/regresjon.md,
//! Q14). Disse funksjonene er testet, men ikke koblet til kommandoene eller grensesnittet før de er
//! prøvd mot ekte oppgaver. De starter fra log-tilpasningen og bruker Levenberg–Marquardt.

use super::{
    Curve, Fit, Points, RegressionError, average, exponential_curve, exponential_regression, fit,
    lm, power_curve, power_regression,
};

/// `y = a·b^x` med minste kvadrater i y. Krever `y > 0` (startverdiene er log-tilpasningen).
pub fn exponential_least_squares(points: &Points) -> Result<Fit, RegressionError> {
    let Curve::Exponential { a, b, x0 } = exponential_regression(points)?.curve else {
        unreachable!("eksponentialregresjonen gir en eksponentialkurve")
    };
    // Skrevet rundt midten av dataene: `y = A·e^(k·(x − xc))`.
    let xc = average(points.iter().map(|p| p.0));
    let k = b.ln();
    let start = [a * (k * (xc - x0)).exp(), k];
    let (p, _) = lm::levenberg_marquardt(
        start,
        points,
        |p, x| p[0] * (p[1] * (x - xc)).exp(),
        |p, x| {
            let grow = (p[1] * (x - xc)).exp();
            [grow, p[0] * (x - xc) * grow]
        },
    );
    if !(p[0] > 0.0 && p[0].is_finite() && p[1].is_finite()) {
        return Err(RegressionError::NoFit);
    }
    let ln_a_at = |x0: f64| p[0].ln() + p[1] * (x0 - xc);
    Ok(fit(exponential_curve(points, ln_a_at, p[1]), points))
}

/// `y = a·e^(k·x)` med minste kvadrater i y: samme kurve som [`exponential_least_squares`].
pub fn natural_exponential_least_squares(points: &Points) -> Result<Fit, RegressionError> {
    let Fit { curve: Curve::Exponential { a, b, x0 }, r_squared } =
        exponential_least_squares(points)?
    else {
        unreachable!("eksponentialregresjonen gir en eksponentialkurve")
    };
    Ok(Fit { curve: Curve::NaturalExponential { a, k: b.ln(), x0 }, r_squared })
}

/// `y = a·x^b` med minste kvadrater i y. Krever `x > 0` og `y > 0`.
pub fn power_least_squares(points: &Points) -> Result<Fit, RegressionError> {
    let Curve::Power { a, b, x0 } = power_regression(points)?.curve else {
        unreachable!("potensregresjonen gir en potenskurve")
    };
    // Skrevet rundt det geometriske snittet: `y = A·(x/xg)^b`.
    let xg = average(points.iter().map(|p| p.0.ln())).exp();
    let start = [a * (xg / x0).powf(b), b];
    let (p, _) = lm::levenberg_marquardt(
        start,
        points,
        |p, x| p[0] * (x / xg).powf(p[1]),
        |p, x| {
            let power = (x / xg).powf(p[1]);
            [power, p[0] * power * (x / xg).ln()]
        },
    );
    if !(p[0] > 0.0 && p[0].is_finite() && p[1].is_finite()) {
        return Err(RegressionError::NoFit);
    }
    let ln_a_at = |x0: f64| p[0].ln() + p[1] * (x0 / xg).ln();
    Ok(fit(power_curve(points, ln_a_at, p[1]), points))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::lm::squared_error;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    fn sse(f: &Fit, points: &Points) -> f64 {
        squared_error(&[0.0], points, &|_, x| f.curve.predict(x))
    }

    #[test]
    fn exact_data_gives_the_same_curve_as_the_log_fit() {
        let points: Vec<_> = (0..8).map(|i| (f64::from(i), 3.0 * 1.5f64.powi(i))).collect();
        let Curve::Exponential { a, b, .. } = exponential_least_squares(&points).unwrap().curve
        else {
            panic!()
        };
        near(a, 3.0, 1e-9);
        near(b, 1.5, 1e-11);
        let Curve::NaturalExponential { k, .. } =
            natural_exponential_least_squares(&points).unwrap().curve
        else {
            panic!()
        };
        near(k, 1.5f64.ln(), 1e-11);
        let points: Vec<_> = (1..8).map(|i| (f64::from(i), 2.0 * f64::from(i).powf(1.7))).collect();
        let Curve::Power { a, b, x0 } = power_least_squares(&points).unwrap().curve else {
            panic!()
        };
        assert_eq!(x0, 1.0);
        near(a, 2.0, 1e-9);
        near(b, 1.7, 1e-10);
    }

    /// Data over flere tierpotenser: log-tilpasningen veier de små verdiene like mye som de store,
    /// minste kvadrater i y lar de store styre. Kurvene blir merkbart forskjellige.
    #[test]
    fn data_over_several_powers_of_ten_differ() {
        let noise = [1.3, 0.75, 1.2, 0.8, 1.25, 0.7, 1.15, 0.85, 1.3, 0.75, 1.0];
        let points: Vec<_> =
            (0..11).map(|i| (i as f64, 2.0 * (0.9 * i as f64).exp() * noise[i])).collect();
        assert!(points[10].1 / points[0].1 > 1e3);
        let log = exponential_regression(&points).unwrap();
        let least = exponential_least_squares(&points).unwrap();
        let (Curve::Exponential { a: a_log, b: b_log, .. }, Curve::Exponential { a, b, .. }) =
            (&log.curve, &least.curve)
        else {
            panic!()
        };
        assert!(sse(&least, &points) < 0.9 * sse(&log, &points));
        assert!((a - a_log).abs() > 0.02 * a_log, "{a} og {a_log}");
        assert!((b - b_log).abs() > 1e-3, "{b} og {b_log}");
        assert!(least.r_squared > log.r_squared);

        let points: Vec<_> =
            (1..12).map(|i| (i as f64, 0.5 * (i as f64).powf(3.0) * noise[i - 1])).collect();
        let log = power_regression(&points).unwrap();
        let least = power_least_squares(&points).unwrap();
        let (Curve::Power { b: b_log, .. }, Curve::Power { b, .. }) = (&log.curve, &least.curve)
        else {
            panic!()
        };
        assert!(sse(&least, &points) < sse(&log, &points));
        assert!((b - b_log).abs() > 1e-3, "{b} og {b_log}");
        assert!(least.r_squared > log.r_squared);
    }

    #[test]
    fn errors() {
        assert_eq!(
            exponential_least_squares(&[(0.0, -1.0), (1.0, 2.0)]),
            Err(RegressionError::NotPositive)
        );
        assert_eq!(
            power_least_squares(&[(0.0, 1.0), (1.0, 2.0)]),
            Err(RegressionError::NotPositive)
        );
        assert_eq!(exponential_least_squares(&[(1.0, 1.0)]), Err(RegressionError::TooFewPoints));
    }
}
