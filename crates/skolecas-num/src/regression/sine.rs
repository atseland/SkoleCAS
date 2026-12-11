//! Harmonisk regresjon `y = a·sin(b·x + c) + d`.
//!
//! Frekvensen finnes først med et minste kvadraters periodogram (generalisert Lomb–Scargle): for
//! hver vinkelfrekvens ω i et rutenett tilpasses `A·sin(ω·t) + B·cos(ω·t) + D` lineært, og de ω
//! som gir minst avvik, blir startverdier. Det virker også når x-verdiene ikke står jevnt. Deretter
//! justeres alle fire parametrene sammen med Levenberg–Marquardt.

use std::f64::consts::PI;

use super::{Curve, Fit, Points, RegressionError, average, check, fit, least_squares, lm, x_range};

/// Høyeste antall frekvenser som prøves.
const MAX_GRID: usize = 4000;
/// Hvor mange av de beste frekvensene som tilpasses videre.
const CANDIDATES: usize = 4;

/// Det lineære steget for én vinkelfrekvens: `[A, B, D]` og summen av kvadrerte avvik.
fn linear_step(points: &Points, omega: f64, origin: f64) -> Option<([f64; 3], f64)> {
    let t = |x: f64| omega * (x - origin);
    let columns = vec![
        points.iter().map(|p| t(p.0).sin()).collect(),
        points.iter().map(|p| t(p.0).cos()).collect(),
        vec![1.0; points.len()],
    ];
    let c = least_squares(columns, points.iter().map(|p| p.1).collect())?;
    let coefficients = [c[0], c[1], c[2]];
    let error = points
        .iter()
        .map(|p| (p.1 - (c[0] * t(p.0).sin() + c[1] * t(p.0).cos() + c[2])).powi(2))
        .sum();
    Some((coefficients, error))
}

/// Vinkelen `c` lagt i intervallet `(−π, π]`.
fn wrapped(c: f64) -> f64 {
    let c = c.rem_euclid(2.0 * PI);
    if c > PI { c - 2.0 * PI } else { c }
}

/// Harmonisk regresjon `y = a·sin(b·x + c) + d`. Krever minst fire ulike x-verdier og at
/// y-verdiene varierer. Gir [`RegressionError::NoSine`] når ingen sinuskurve forklarer dataene
/// bedre enn en vannrett linje.
pub fn sine_regression(points: &Points) -> Result<Fit, RegressionError> {
    check(points, 4)?;
    let (lo, hi) = x_range(points);
    let mut xs: Vec<f64> = points.iter().map(|p| p.0).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let mut gaps: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let typical_gap = gaps[gaps.len() / 2];
    let mean = average(points.iter().map(|p| p.1));
    let total: f64 = points.iter().map(|p| (p.1 - mean).powi(2)).sum();
    let size: f64 = points.iter().map(|p| p.1 * p.1).sum();
    if total <= 1e-24 * size {
        return Err(RegressionError::NoSine);
    }

    // Fra en halv periode over hele dataene til to punkter per periode der de typisk står.
    let lowest = PI / (hi - lo);
    let highest = PI / typical_gap;
    let step = (lowest / 8.0).max((highest - lowest) / MAX_GRID as f64);
    let grid: Vec<(f64, [f64; 3], f64)> = (0..)
        .map(|i| lowest + step * f64::from(i))
        .take_while(|omega| *omega <= highest * (1.0 + 1e-12))
        .filter_map(|omega| linear_step(points, omega, lo).map(|(c, e)| (omega, c, e)))
        .collect();
    // De lokale minstepunktene i periodogrammet, best først.
    let mut minima: Vec<usize> = (0..grid.len())
        .filter(|&i| {
            let left = i == 0 || grid[i - 1].2 >= grid[i].2;
            let right = i + 1 == grid.len() || grid[i + 1].2 >= grid[i].2;
            left && right
        })
        .collect();
    minima.sort_by(|&i, &j| grid[i].2.total_cmp(&grid[j].2));

    let model = |p: &[f64; 4], x: f64| p[0] * (p[1] * (x - lo) + p[2]).sin() + p[3];
    let gradient = |p: &[f64; 4], x: f64| {
        let t = x - lo;
        let angle = p[1] * t + p[2];
        let slope = p[0] * angle.cos();
        [angle.sin(), slope * t, slope, 1.0]
    };
    let best = minima
        .into_iter()
        .take(CANDIDATES)
        .map(|i| {
            let (omega, [sin, cos, d], _) = grid[i];
            // A·sin + B·cos = a·sin(ω·t + c) med a = √(A² + B²) og c = atan2(B, A).
            let start = [sin.hypot(cos), omega, cos.atan2(sin), d];
            lm::levenberg_marquardt(start, points, model, gradient)
        })
        .filter(|(p, error)| error.is_finite() && p.iter().all(|v| v.is_finite()) && p[0] != 0.0)
        // Like gode kurver (få punkter): den med minst utslag.
        .min_by(|(p, e), (q, f)| {
            let tie = 1e-9 * total;
            if (e - f).abs() <= tie { p[0].abs().total_cmp(&q[0].abs()) } else { e.total_cmp(f) }
        })
        .ok_or(RegressionError::NoSine)?;
    let [mut a, mut b, mut c, d] = best.0;
    if b < 0.0 {
        // a·sin(−|b|·t + c) = a·sin(|b|·t + π − c)
        (b, c) = (-b, PI - c);
    }
    if a < 0.0 {
        (a, c) = (-a, c + PI);
    }
    let curve = Curve::Sine { a, b, c: wrapped(c - b * lo), d };
    let fitted = fit(curve, points);
    let spread = points.iter().map(|p| (p.1 - mean).abs()).fold(0.0, f64::max);
    // R² er NaN eller ikke positiv: ikke bedre enn snittet.
    if fitted.r_squared.is_nan() || fitted.r_squared <= 0.0 || a > 100.0 * spread {
        return Err(RegressionError::NoSine);
    }
    Ok(fitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    fn parameters(f: &Fit) -> (f64, f64, f64, f64) {
        let Curve::Sine { a, b, c, d } = f.curve else { panic!("{:?}", f.curve) };
        (a, b, c, d)
    }

    #[test]
    fn even_data() {
        let points: Vec<_> = (0..30)
            .map(|i| {
                let x = 0.3 * f64::from(i);
                (x, 3.0 * (2.0 * x + 0.5).sin() + 1.0)
            })
            .collect();
        let f = sine_regression(&points).unwrap();
        let (a, b, c, d) = parameters(&f);
        near(a, 3.0, 1e-8);
        near(b, 2.0, 1e-9);
        near(c, 0.5, 1e-8);
        near(d, 1.0, 1e-8);
        near(f.r_squared, 1.0, 1e-12);
    }

    #[test]
    fn uneven_data_with_noise_and_far_from_origin() {
        // Ujevne x-verdier, en periode på 12 (måneder), og x langt fra origo.
        let xs = [2.0, 3.5, 5.0, 5.5, 8.0, 9.0, 11.5, 13.0, 14.0, 17.0, 19.5, 21.0, 23.0, 26.0];
        let points: Vec<_> = xs
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                let x = 2000.0 + x;
                let wobble = if i % 2 == 0 { 0.1 } else { -0.1 };
                (x, 8.0 * (PI / 6.0 * x - 1.0).sin() + 12.0 + wobble)
            })
            .collect();
        let f = sine_regression(&points).unwrap();
        let (a, b, _, d) = parameters(&f);
        near(a, 8.0, 0.1);
        near(b, PI / 6.0, 1e-3);
        near(d, 12.0, 0.1);
        assert!(f.r_squared > 0.99);
        for &(x, y) in &points {
            near(f.curve.predict(x), y, 0.3);
        }
    }

    #[test]
    fn negative_amplitude_and_phase_are_normalized() {
        let points: Vec<_> = (0..20)
            .map(|i| {
                let x = 0.5 * f64::from(i);
                (x, -2.0 * (1.3 * x - 2.8).sin())
            })
            .collect();
        let f = sine_regression(&points).unwrap();
        let (a, b, c, _) = parameters(&f);
        assert!(a > 0.0 && b > 0.0 && c > -PI && c <= PI);
        near(a, 2.0, 1e-8);
        near(b, 1.3, 1e-9);
        for &(x, y) in &points {
            near(f.curve.predict(x), y, 1e-8);
        }
    }

    #[test]
    fn errors() {
        let three = [(0.0, 1.0), (1.0, 2.0), (2.0, 0.0)];
        assert_eq!(sine_regression(&three), Err(RegressionError::TooFewPoints));
        let flat: Vec<_> = (0..8).map(|i| (f64::from(i), 5.0)).collect();
        assert_eq!(sine_regression(&flat), Err(RegressionError::NoSine));
        assert_eq!(
            sine_regression(&[(0.0, 1.0), (1.0, f64::NAN), (2.0, 0.0), (3.0, 1.0)]),
            Err(RegressionError::NotFinite)
        );
    }
}
