//! Bestemte integraler med adaptiv Gauss–Kronrod (10-punkts Gauss i 21-punkts Kronrod).

use serde::{Deserialize, Serialize};
use skolecas_expr::{BinaryOp, Env, Expr};

use crate::func::eval_at;
use crate::search::roots_of;

/// Resultatet av en numerisk integrasjon.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Integral {
    /// Verdien; NaN hvis integranden er udefinert i en del av intervallet.
    pub value: f64,
    /// Anslått absolutt feil.
    pub error: f64,
    /// Om feilkravet (10⁻¹⁰ absolutt eller relativt) ble nådd. `false` for divergente integraler.
    pub converged: bool,
}

/// Kronrod-nodene (positive halvdel, midtpunktet sist). Oddetallsindeksene er Gauss-nodene.
const NODES: [f64; 11] = [
    0.995_657_163_025_808_1,
    0.973_906_528_517_171_7,
    0.930_157_491_355_708_2,
    0.865_063_366_688_984_5,
    0.780_817_726_586_416_9,
    0.679_409_568_299_024_4,
    0.562_757_134_668_604_7,
    0.433_395_394_129_247_2,
    0.294_392_862_701_460_2,
    0.148_874_338_981_631_2,
    0.0,
];
const KRONROD: [f64; 11] = [
    0.011_694_638_867_371_874,
    0.032_558_162_307_964_73,
    0.054_755_896_574_351_995,
    0.075_039_674_810_919_96,
    0.093_125_454_583_697_6,
    0.109_387_158_802_297_64,
    0.123_491_976_262_065_85,
    0.134_709_217_311_473_34,
    0.142_775_938_577_060_09,
    0.147_739_104_901_338_49,
    0.149_445_554_002_916_9,
];
const GAUSS: [f64; 5] = [
    0.066_671_344_308_688_14,
    0.149_451_349_150_580_6,
    0.219_086_362_515_982_04,
    0.269_266_719_309_996_35,
    0.295_524_224_714_752_87,
];

const MAX_INTERVALS: usize = 1000;
const TOLERANCE: f64 = 1e-10;
/// Antall deler intervallet prøves i for å finne smale topper.
const PEAK_SAMPLES: usize = 4000;
/// Flest topper intervallet deles ved.
const MAX_PEAKS: usize = 64;

#[derive(Debug, Clone, Copy)]
struct Piece {
    a: f64,
    b: f64,
    value: f64,
    error: f64,
}

fn gk21(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Piece {
    let center = 0.5 * (a + b);
    let half = 0.5 * (b - a);
    let fc = f(center);
    let mut kronrod = KRONROD[10] * fc;
    let mut gauss = 0.0;
    let mut values = [(0.0, 0.0); 10];
    for i in 0..10 {
        let pair = (f(center - half * NODES[i]), f(center + half * NODES[i]));
        values[i] = pair;
        kronrod += KRONROD[i] * (pair.0 + pair.1);
        if i % 2 == 1 {
            gauss += GAUSS[i / 2] * (pair.0 + pair.1);
        }
    }
    let mean = 0.5 * kronrod;
    let spread = half
        * (KRONROD[10] * (fc - mean).abs()
            + (0..10)
                .map(|i| KRONROD[i] * ((values[i].0 - mean).abs() + (values[i].1 - mean).abs()))
                .sum::<f64>());
    let value = kronrod * half;
    let mut error = ((kronrod - gauss) * half).abs();
    // QUADPACKs skalering av differansen mellom reglene.
    if spread != 0.0 && error != 0.0 {
        error = spread * (200.0 * error / spread).powf(1.5).min(1.0);
    }
    error = error.max(50.0 * f64::EPSILON * value.abs());
    if !value.is_finite() || !error.is_finite() {
        return Piece { a, b, value: f64::NAN, error: f64::INFINITY };
    }
    Piece { a, b, value, error }
}

pub(crate) fn integrate_fn(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Integral {
    if !(a.is_finite() && b.is_finite()) {
        return Integral { value: f64::NAN, error: f64::INFINITY, converged: false };
    }
    if a == b {
        return Integral { value: 0.0, error: 0.0, converged: true };
    }
    if a > b {
        let r = integrate_fn(f, b, a);
        return Integral { value: -r.value, ..r };
    }
    // Starter med flere biter, og deler ved toppene, så smale topper ikke faller mellom nodene.
    let mut cuts = crate::linspace(a, b, 9);
    cuts.extend(around_peaks(f, a, b));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut pieces: Vec<Piece> = cuts.windows(2).map(|w| gk21(f, w[0], w[1])).collect();
    loop {
        let value: f64 = pieces.iter().map(|p| p.value).sum();
        let error: f64 = pieces.iter().map(|p| p.error).sum();
        if error <= TOLERANCE.max(TOLERANCE * value.abs()) {
            return Integral { value, error, converged: true };
        }
        let (worst, piece) = pieces
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.error.total_cmp(&y.1.error))
            .map(|(i, p)| (i, *p))
            .expect("minst én bit");
        let m = 0.5 * (piece.a + piece.b);
        let too_narrow =
            piece.b - piece.a <= 100.0 * f64::EPSILON * piece.a.abs().max(piece.b.abs());
        if pieces.len() >= MAX_INTERVALS || too_narrow {
            return Integral { value, error, converged: false };
        }
        pieces[worst] = gk21(f, piece.a, m);
        pieces.push(gk21(f, m, piece.b));
    }
}

/// Delepunkter rundt de høyeste toppene til `|f|` i en jevn prøve av intervallet.
fn around_peaks(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Vec<f64> {
    let xs = crate::linspace(a, b, PEAK_SAMPLES + 1);
    let ys: Vec<f64> = xs.iter().map(|&x| f(x).abs()).collect();
    let mut peaks: Vec<usize> = (1..PEAK_SAMPLES)
        .filter(|&i| ys[i].is_finite() && ys[i] > ys[i - 1] && ys[i] >= ys[i + 1])
        .collect();
    peaks.sort_by(|&i, &j| ys[j].total_cmp(&ys[i]));
    peaks.iter().take(MAX_PEAKS).flat_map(|&i| [xs[i - 1], xs[i], xs[i + 1]]).collect()
}

/// Integralet av `expr` fra `a` til `b` (endelige grenser). `a > b` gir motsatt fortegn.
///
/// En funksjon som er null i alle prøvepunktene, kan ha en topp smalere enn avstanden mellom dem.
/// Svaret 0 meldes da som usikkert (`converged: false`).
pub fn integrate(expr: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Integral {
    let f = |x: f64| eval_at(expr, var, env, x);
    let result = integrate_fn(&f, a, b);
    if result.value == 0.0 && a != b && result.converged && expr.mentions(var) {
        let unseen = crate::linspace(a, b, PEAK_SAMPLES + 1).into_iter().all(|x| f(x) == 0.0);
        if unseen {
            return Integral { error: f64::INFINITY, converged: false, ..result };
        }
    }
    result
}

/// Arealet mellom grafene til `f` og `g` fra `a` til `b`: ∫|f − g|, delt i skjæringspunktene.
/// Rekkefølgen på grensene har ikke noe å si.
pub fn area_between(f: &Expr, g: &Expr, var: &str, env: &dyn Env, a: f64, b: f64) -> Integral {
    let (a, b) = (a.min(b), a.max(b));
    let difference = Expr::binary(BinaryOp::Sub, f.clone(), g.clone());
    let d = |x: f64| eval_at(&difference, var, env, x);
    let mut cuts = vec![a];
    if a < b && (b - a).is_finite() {
        cuts.extend(roots_of(&d, a, b).points.into_iter().filter(|&x| x > a && x < b));
    }
    cuts.push(b);
    let mut total = Integral { value: 0.0, error: 0.0, converged: true };
    for w in cuts.windows(2) {
        let part = integrate_fn(&d, w[0], w[1]);
        total.value += part.value.abs();
        total.error += part.error;
        total.converged &= part.converged;
    }
    total
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use skolecas_expr::{EmptyEnv, parse};

    use super::*;

    fn i(s: &str, a: f64, b: f64) -> Integral {
        integrate(&parse(s).unwrap(), "x", &EmptyEnv, a, b)
    }

    #[test]
    fn rule_constants() {
        let k: f64 = 2.0 * KRONROD[..10].iter().sum::<f64>() + KRONROD[10];
        let g: f64 = 2.0 * GAUSS.iter().sum::<f64>();
        assert!((k - 2.0).abs() < 1e-15 && (g - 2.0).abs() < 1e-15, "{k} {g}");
        // Kronrod-regelen er eksakt til grad 31, Gauss til grad 19.
        for n in [2, 10, 18, 30] {
            let p = gk21(&|x| x.powi(n), -1.0, 1.0);
            assert!((p.value - 2.0 / f64::from(n + 1)).abs() < 1e-15, "grad {n}: {}", p.value);
        }
        let gauss: f64 = (0..5).map(|i| 2.0 * GAUSS[i] * NODES[2 * i + 1].powi(18)).sum();
        assert!((gauss - 2.0 / 19.0).abs() < 1e-15);
    }

    #[test]
    fn common_integrals() {
        for (s, a, b, want) in [
            ("x^2", 0.0, 3.0, 9.0),
            ("sin(x)", 0.0, PI, 2.0),
            ("exp(x)", 0.0, 1.0, std::f64::consts::E - 1.0),
            ("x^2", 3.0, 0.0, -9.0),
            ("sqrt(x)", 0.0, 1.0, 2.0 / 3.0),
            ("1/sqrt(x)", 0.0, 1.0, 2.0),
            ("1/sqrt(abs(x))", -1.0, 1.0, 4.0),
            ("floor(x)", 0.0, 3.0, 3.0),
            ("exp(-1000(x - 0.3)^2)", -10.0, 10.0, (PI / 1000.0).sqrt()),
        ] {
            let r = i(s, a, b);
            assert!(r.converged && (r.value - want).abs() < 1e-8, "{s}: {r:?}");
        }
        assert_eq!(i("x", 2.0, 2.0).value, 0.0);
    }

    #[test]
    fn divergent_or_undefined() {
        assert!(!i("1/x", 0.0, 1.0).converged);
        assert!(!i("1/x", -1.0, 2.0).converged);
        let r = i("sqrt(x)", -1.0, 1.0);
        assert!(!r.converged && r.value.is_nan());
        assert!(!i("x", 0.0, f64::INFINITY).converged);
    }

    #[test]
    fn areas() {
        let (f, g) = (parse("x^3").unwrap(), parse("x").unwrap());
        let r = area_between(&f, &g, "x", &EmptyEnv, -1.0, 1.0);
        assert!(r.converged && (r.value - 0.5).abs() < 1e-10);
        let (f, g) = (parse("x^2").unwrap(), parse("x + 2").unwrap());
        let r = area_between(&f, &g, "x", &EmptyEnv, 2.0, -1.0);
        assert!((r.value - 4.5).abs() < 1e-10);
    }
}
