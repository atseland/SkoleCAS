//! Røtter i polynomer gitt ved flyttallskoeffisienter.

use super::Charge;
use super::line::dedupe;

/// Halvering helt ned til maskinpresisjon.
fn halve(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let negative = f(a) < 0.0;
    for _ in 0..2000 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b {
            break;
        }
        let v = f(m);
        if v == 0.0 {
            return m;
        }
        if (v < 0.0) == negative { a = m } else { b = m }
    }
    0.5 * (a + b)
}

/// Verdien av polynomet med koeffisientene `c` (fra grad 0) i `x`.
pub fn horner(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, k| acc * x + k)
}

/// Alle reelle røtter i et polynom (koeffisienter fra grad 0), isolert via de deriverte.
pub fn polynomial_roots(c: &[f64], charge: Charge) -> Vec<f64> {
    if charge((c.len() * c.len()) as u64 * 8) {
        return Vec::new();
    }
    let mut c = c.to_vec();
    while c.last() == Some(&0.0) {
        c.pop();
    }
    match c.len() {
        0 | 1 => return Vec::new(),
        2 => return vec![-c[0] / c[1]],
        _ => {}
    }
    let derivative: Vec<f64> = c.iter().enumerate().skip(1).map(|(i, k)| k * i as f64).collect();
    let lead = c[c.len() - 1];
    let bound = 1.0 + c.iter().map(|k| (k / lead).abs()).fold(0.0, f64::max);
    let mut marks = vec![-bound];
    marks.extend(polynomial_roots(&derivative, charge).into_iter().filter(|x| x.abs() < bound));
    marks.push(bound);
    let f = |x: f64| horner(&c, x);
    // Avrundingsfeilen i Horners metode vokser med summen av leddenes tallverdier.
    let magnitudes: Vec<f64> = c.iter().map(|k| k.abs()).collect();
    let noise = |x: f64| 8.0 * f64::EPSILON * horner(&magnitudes, x.abs()) * c.len() as f64;
    let mut out = Vec::new();
    for w in marks.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (fa, fb) = (f(a), f(b));
        if (fa < 0.0) != (fb < 0.0) && fa != 0.0 && fb != 0.0 {
            // Et polynom har ingen poler, så fortegnsskiftet er alltid en rot.
            out.push(halve(&f, a, b));
        }
    }
    for m in &marks {
        if f(*m).abs() <= noise(*m) {
            out.push(*m);
        }
    }
    dedupe(out)
}

/// Alle komplekse røtter (Durand–Kerner), som `(reell, imaginær)`.
pub fn complex_roots(c: &[f64]) -> Vec<(f64, f64)> {
    let degree = c.len().saturating_sub(1);
    if degree == 0 {
        return Vec::new();
    }
    let lead = c[degree];
    let c: Vec<f64> = c.iter().map(|k| k / lead).collect();
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let mut seed = (1.0, 0.0);
    let mut z: Vec<(f64, f64)> = (0..degree)
        .map(|_| {
            seed = mul(seed, (0.4, 0.9));
            seed
        })
        .collect();
    for _ in 0..1000 {
        let mut moved = 0.0f64;
        for i in 0..degree {
            let p = c.iter().rev().fold((0.0, 0.0), |acc, k| {
                let t = mul(acc, z[i]);
                (t.0 + k, t.1)
            });
            let mut q = (1.0, 0.0);
            for j in 0..degree {
                if i != j {
                    q = mul(q, (z[i].0 - z[j].0, z[i].1 - z[j].1));
                }
            }
            let n = q.0 * q.0 + q.1 * q.1;
            if n == 0.0 {
                continue;
            }
            let t = mul(p, (q.0 / n, -q.1 / n));
            z[i] = (z[i].0 - t.0, z[i].1 - t.1);
            moved = moved.max(t.0.abs() + t.1.abs());
        }
        if moved < 1e-14 {
            break;
        }
    }
    z.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    z
}
