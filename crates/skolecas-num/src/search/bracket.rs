//! Innsnevring av et intervall: halvering og gylne snitt.

/// Hva halveringen skal gjøre med midtpunktet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Half {
    /// Midtpunktet erstatter den første enden.
    First,
    /// Midtpunktet erstatter den andre enden.
    Second,
    /// Midtpunktet er svaret.
    Here,
}

impl Half {
    /// [`Half::First`] når `first`, ellers [`Half::Second`].
    pub(super) fn first_if(first: bool) -> Half {
        if first { Half::First } else { Half::Second }
    }
}

/// Halver mellom `a` og `b` (i hvilken som helst rekkefølge) til midtpunktet faller sammen med en
/// ende, `choose` svarer [`Half::Here`] eller `steps` halveringer er brukt. Gir endene.
#[expect(
    clippy::float_cmp,
    reason = "halveringen stopper når midtpunktet er et av endepunktene: ingen flere flyttall mellom"
)]
pub(super) fn bisection(
    mut a: f64,
    mut b: f64,
    steps: usize,
    mut choose: impl FnMut(f64) -> Half,
) -> (f64, f64) {
    for _ in 0..steps {
        let m = f64::midpoint(a, b);
        if m == a || m == b {
            break;
        }
        match choose(m) {
            Half::First => a = m,
            Half::Second => b = m,
            Half::Here => return (m, m),
        }
    }
    (a, b)
}

const GOLDEN: f64 = 0.618_033_988_749_894_9;

/// Gylne snitt: punktet i `[a, b]` der `f` er minst, og verdien der. Udefinerte verdier regnes
/// som store.
pub(super) fn golden_min(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    let mut c = b - GOLDEN * (b - a);
    let mut d = a + GOLDEN * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..90 {
        if c >= d {
            break;
        }
        if fc < fd || fd.is_nan() {
            (b, d, fd) = (d, c, fc);
            c = b - GOLDEN * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + GOLDEN * (b - a);
            fd = f(d);
        }
    }
    if fc < fd || fd.is_nan() { (c, fc) } else { (d, fd) }
}

/// Gylne snitt for `|f|`: begge indre punkter regnes på nytt i hver runde, og svaret er midten av
/// det siste intervallet. Brukes for røtter uten fortegnsskifte i den symbolske motorens søk.
pub(super) fn golden_min_abs(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    for _ in 0..100 {
        let c = b - GOLDEN * (b - a);
        let d = a + GOLDEN * (b - a);
        if f(c).abs() < f(d).abs() {
            b = d;
        } else {
            a = c;
        }
    }
    f64::midpoint(a, b)
}
