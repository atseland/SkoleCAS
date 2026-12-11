//! Sannsynlighetsfordelinger: punktsannsynlighet/tetthet, kumulativ fordeling og invers.
//!
//! Konstruktørene gir `None` for ugyldige parametre. Inversfunksjonene gir `None` for `p`
//! utenfor `[0, 1]`.

use std::f64::consts::PI;

use serde::Serialize;

use crate::special::{beta_i, erfc, gamma_pq, ln_choose, ln_gamma};

/// En fordeling over heltall.
pub trait Discrete {
    /// P(X = k).
    fn pmf(&self, k: i64) -> f64;
    /// P(X ≤ k).
    fn cdf(&self, k: i64) -> f64;
    /// P(X > k), nøyaktig også langt ute i halen.
    fn sf(&self, k: i64) -> f64;
    /// Minste og største mulige verdi (`None` = ubegrenset).
    fn support(&self) -> (i64, Option<i64>);
    fn mean(&self) -> f64;
    fn variance(&self) -> f64;

    /// P(a ≤ X ≤ b).
    fn between(&self, a: i64, b: i64) -> f64 {
        if a > b {
            return 0.0;
        }
        let before = a.saturating_sub(1);
        let below = self.cdf(before);
        // Regner i den halen der tallene er minst, for å unngå kansellering.
        let p = if below > 0.5 { self.sf(before) - self.sf(b) } else { self.cdf(b) - below };
        p.max(0.0)
    }

    /// Minste `k` med P(X ≤ k) ≥ p. `p = 0` gir minste mulige verdi; `p = 1` gir den største,
    /// eller `None` når den ikke finnes.
    #[expect(clippy::float_cmp, reason = "sannsynligheten nøyaktig 1 er et kanttilfelle")]
    fn inverse_cdf(&self, p: f64) -> Option<i64> {
        let (min, max) = self.support();
        if !(0.0..=1.0).contains(&p) {
            return None;
        }
        if p == 0.0 {
            return Some(min);
        }
        if p == 1.0 {
            return max;
        }
        // Slingringsmonn for avrunding når p treffer en kumulativ verdi. I øvre halvdel
        // sammenliknes halene, så monnet blir lite også tett ved p = 1; i tillegg kommer
        // avrundingen av selve p.
        let reached = |k: i64| {
            if p > 0.5 {
                self.sf(k) <= (1.0 - p) * (1.0 + 1e-12) + f64::EPSILON / 2.0
            } else {
                self.cdf(k) >= p * (1.0 - 1e-12)
            }
        };
        let mut hi = match max {
            Some(max) => max,
            None => {
                let mut hi = min + 1;
                while !reached(hi) {
                    hi = hi.checked_mul(2)?;
                }
                hi
            }
        };
        let mut lo = min;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if reached(mid) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Some(lo)
    }
}

/// En kontinuerlig fordeling.
pub trait Continuous {
    /// Sannsynlighetstettheten i `x`.
    fn pdf(&self, x: f64) -> f64;
    /// P(X ≤ x).
    fn cdf(&self, x: f64) -> f64;
    /// P(X > x), nøyaktig også langt ute i halen.
    fn sf(&self, x: f64) -> f64;
    /// `x` med P(X ≤ x) = p.
    fn inverse_cdf(&self, p: f64) -> Option<f64>;
    fn mean(&self) -> f64;
    fn variance(&self) -> f64;

    /// P(a ≤ X ≤ b).
    fn between(&self, a: f64, b: f64) -> f64 {
        if a > b {
            return 0.0;
        }
        // Regner i den halen der tallene er minst, for å unngå kansellering.
        let p = if self.cdf(a) > 0.5 { self.sf(a) - self.sf(b) } else { self.cdf(b) - self.cdf(a) };
        p.max(0.0)
    }
}

/// Dobler og halverer til overgangen der `below` blir usann, fra og med `lower`.
fn bisect_up(lower: f64, below: impl Fn(f64) -> bool) -> f64 {
    let mut lo = lower;
    let mut hi = lower + 1.0;
    while below(hi) && hi < f64::MAX / 4.0 {
        lo = hi;
        hi = lower + 2.0 * (hi - lower);
    }
    for _ in 0..1100 {
        let mid = lo + 0.5 * (hi - lo);
        if mid <= lo || mid >= hi {
            break;
        }
        if below(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo + 0.5 * (hi - lo)
}

/// For en fordeling symmetrisk om 0: `x ≥ 0` med P(X > x) = `tail ≤ 1/2`.
fn upper_quantile(d: &dyn Continuous, tail: f64) -> f64 {
    bisect_up(0.0, |x| d.sf(x) > tail)
}

fn probability(p: f64) -> bool {
    (0.0..=1.0).contains(&p)
}

fn positive(x: f64) -> bool {
    x > 0.0 && x.is_finite()
}

/// Største tillatte heltallsparameter.
const MAX_COUNT: u64 = 1_000_000_000;

/// Binomisk fordeling: antall suksesser i `n` uavhengige forsøk med sannsynlighet `p`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Binomial {
    n: u64,
    p: f64,
}

impl Binomial {
    pub fn new(n: u64, p: f64) -> Option<Self> {
        (n <= MAX_COUNT && probability(p)).then_some(Self { n, p })
    }
}

impl Discrete for Binomial {
    #[expect(clippy::float_cmp, reason = "sannsynlighetene 0 og 1 er eksakte kanttilfeller")]
    fn pmf(&self, k: i64) -> f64 {
        if k < 0 || k as u64 > self.n {
            return 0.0;
        }
        let k = k as u64;
        if self.p == 0.0 || self.p == 1.0 {
            let certain = if self.p == 0.0 { 0 } else { self.n };
            return if k == certain { 1.0 } else { 0.0 };
        }
        (ln_choose(self.n, k) + k as f64 * self.p.ln() + (self.n - k) as f64 * (-self.p).ln_1p())
            .exp()
    }

    fn cdf(&self, k: i64) -> f64 {
        if k < 0 {
            0.0
        } else if k as u64 >= self.n {
            1.0
        } else {
            beta_i((self.n - k as u64) as f64, k as f64 + 1.0, 1.0 - self.p, self.p)
        }
    }

    fn sf(&self, k: i64) -> f64 {
        if k < 0 {
            1.0
        } else if k as u64 >= self.n {
            0.0
        } else {
            beta_i(k as f64 + 1.0, (self.n - k as u64) as f64, self.p, 1.0 - self.p)
        }
    }

    fn support(&self) -> (i64, Option<i64>) {
        (0, Some(self.n as i64))
    }

    fn mean(&self) -> f64 {
        self.n as f64 * self.p
    }

    fn variance(&self) -> f64 {
        self.n as f64 * self.p * (1.0 - self.p)
    }
}

/// Hypergeometrisk fordeling: antall «gunstige» når `draws` trekkes uten tilbakelegging fra en
/// populasjon på `population` der `successes` er gunstige. Populasjonen er høyst 10 millioner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Hypergeometric {
    population: u64,
    successes: u64,
    draws: u64,
}

impl Hypergeometric {
    pub fn new(population: u64, successes: u64, draws: u64) -> Option<Self> {
        (population <= 10_000_000 && successes <= population && draws <= population)
            .then_some(Self { population, successes, draws })
    }

    fn bounds(&self) -> (i64, i64) {
        let min = (self.draws + self.successes).saturating_sub(self.population);
        (min as i64, self.draws.min(self.successes) as i64)
    }

    /// Summen av en hale, ledd for ledd bort fra forventningen, så langt leddene teller.
    fn tail(&self, terms: impl Iterator<Item = i64>) -> f64 {
        let mut total = 0.0;
        for k in terms {
            let term = self.pmf(k);
            total += term;
            if term <= total * 1e-17 {
                break;
            }
        }
        total.min(1.0)
    }

    /// `(P(X ≤ k), P(X > k))` for `min ≤ k < max`. Halen bortenfor forventningen summeres.
    fn split(&self, k: i64) -> (f64, f64) {
        let (min, max) = self.bounds();
        if (k as f64) < self.mean() {
            let lower = self.tail((min..=k).rev());
            (lower, 1.0 - lower)
        } else {
            let upper = self.tail(k + 1..=max);
            (1.0 - upper, upper)
        }
    }
}

impl Discrete for Hypergeometric {
    fn pmf(&self, k: i64) -> f64 {
        let (min, max) = self.bounds();
        if k < min || k > max {
            return 0.0;
        }
        let k = k as u64;
        (ln_choose(self.successes, k) + ln_choose(self.population - self.successes, self.draws - k)
            - ln_choose(self.population, self.draws))
        .exp()
    }

    fn cdf(&self, k: i64) -> f64 {
        let (min, max) = self.bounds();
        if k < min {
            return 0.0;
        }
        if k >= max {
            return 1.0;
        }
        self.split(k).0
    }

    fn sf(&self, k: i64) -> f64 {
        let (min, max) = self.bounds();
        if k < min {
            1.0
        } else if k >= max {
            0.0
        } else {
            self.split(k).1
        }
    }

    fn support(&self) -> (i64, Option<i64>) {
        let (min, max) = self.bounds();
        (min, Some(max))
    }

    fn mean(&self) -> f64 {
        if self.population == 0 {
            return 0.0;
        }
        self.draws as f64 * self.successes as f64 / self.population as f64
    }

    fn variance(&self) -> f64 {
        if self.population <= 1 {
            return 0.0;
        }
        let n = self.population as f64;
        let share = self.successes as f64 / n;
        self.draws as f64 * share * (1.0 - share) * (n - self.draws as f64) / (n - 1.0)
    }
}

/// Poissonfordeling med forventning `lambda` (høyst 10⁹).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Poisson {
    lambda: f64,
}

impl Poisson {
    pub fn new(lambda: f64) -> Option<Self> {
        (positive(lambda) && lambda <= MAX_COUNT as f64).then_some(Self { lambda })
    }
}

impl Discrete for Poisson {
    fn pmf(&self, k: i64) -> f64 {
        if k < 0 {
            return 0.0;
        }
        let k = k as f64;
        (k * self.lambda.ln() - self.lambda - ln_gamma(k + 1.0)).exp()
    }

    fn cdf(&self, k: i64) -> f64 {
        if k < 0 { 0.0 } else { gamma_pq(k as f64 + 1.0, self.lambda).1 }
    }

    fn sf(&self, k: i64) -> f64 {
        if k < 0 { 1.0 } else { gamma_pq(k as f64 + 1.0, self.lambda).0 }
    }

    fn support(&self) -> (i64, Option<i64>) {
        (0, None)
    }

    fn mean(&self) -> f64 {
        self.lambda
    }

    fn variance(&self) -> f64 {
        self.lambda
    }
}

/// Normalfordeling med forventning `mu` og standardavvik `sigma`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Normal {
    mu: f64,
    sigma: f64,
}

impl Normal {
    pub fn new(mu: f64, sigma: f64) -> Option<Self> {
        (mu.is_finite() && positive(sigma)).then_some(Self { mu, sigma })
    }

    pub fn standard() -> Self {
        Self { mu: 0.0, sigma: 1.0 }
    }
}

impl Continuous for Normal {
    fn pdf(&self, x: f64) -> f64 {
        let z = (x - self.mu) / self.sigma;
        (-0.5 * z * z).exp() / (self.sigma * (2.0 * PI).sqrt())
    }

    fn cdf(&self, x: f64) -> f64 {
        0.5 * erfc(-(x - self.mu) / (self.sigma * std::f64::consts::SQRT_2))
    }

    fn sf(&self, x: f64) -> f64 {
        0.5 * erfc((x - self.mu) / (self.sigma * std::f64::consts::SQRT_2))
    }

    #[expect(clippy::float_cmp, reason = "sannsynlighetene 0, 1/2 og 1 er eksakte kanttilfeller")]
    fn inverse_cdf(&self, p: f64) -> Option<f64> {
        if !probability(p) {
            return None;
        }
        if p == 0.0 || p == 1.0 {
            return Some(if p == 0.0 { f64::NEG_INFINITY } else { f64::INFINITY });
        }
        if p == 0.5 {
            return Some(self.mu);
        }
        // Løser i øvre hale av standardfordelingen og speiler.
        let z = upper_quantile(&Self::standard(), p.min(1.0 - p));
        Some(self.mu + self.sigma * if p > 0.5 { z } else { -z })
    }

    fn mean(&self) -> f64 {
        self.mu
    }

    fn variance(&self) -> f64 {
        self.sigma * self.sigma
    }
}

/// Uniform fordeling på `[a, b]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Uniform {
    a: f64,
    b: f64,
}

impl Uniform {
    pub fn new(a: f64, b: f64) -> Option<Self> {
        (a < b && (b - a).is_finite()).then_some(Self { a, b })
    }
}

impl Continuous for Uniform {
    fn pdf(&self, x: f64) -> f64 {
        if x < self.a || x > self.b { 0.0 } else { 1.0 / (self.b - self.a) }
    }

    fn cdf(&self, x: f64) -> f64 {
        ((x - self.a) / (self.b - self.a)).clamp(0.0, 1.0)
    }

    fn sf(&self, x: f64) -> f64 {
        ((self.b - x) / (self.b - self.a)).clamp(0.0, 1.0)
    }

    fn inverse_cdf(&self, p: f64) -> Option<f64> {
        probability(p).then_some(self.a + p * (self.b - self.a))
    }

    fn mean(&self) -> f64 {
        f64::midpoint(self.a, self.b)
    }

    fn variance(&self) -> f64 {
        (self.b - self.a).powi(2) / 12.0
    }
}

/// Eksponentialfordeling med rate `lambda`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Exponential {
    lambda: f64,
}

impl Exponential {
    pub fn new(lambda: f64) -> Option<Self> {
        positive(lambda).then_some(Self { lambda })
    }
}

impl Continuous for Exponential {
    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 { 0.0 } else { self.lambda * (-self.lambda * x).exp() }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= 0.0 { 0.0 } else { -(-self.lambda * x).exp_m1() }
    }

    fn sf(&self, x: f64) -> f64 {
        if x <= 0.0 { 1.0 } else { (-self.lambda * x).exp() }
    }

    fn inverse_cdf(&self, p: f64) -> Option<f64> {
        probability(p).then(|| -(-p).ln_1p() / self.lambda)
    }

    fn mean(&self) -> f64 {
        1.0 / self.lambda
    }

    fn variance(&self) -> f64 {
        1.0 / (self.lambda * self.lambda)
    }
}

/// Students t-fordeling med `df > 0` frihetsgrader.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StudentT {
    df: f64,
}

impl StudentT {
    pub fn new(df: f64) -> Option<Self> {
        (positive(df) && df <= 1e9).then_some(Self { df })
    }

    /// P(X > |x|).
    fn tail(&self, x: f64) -> f64 {
        let t2 = x * x;
        if t2.is_infinite() {
            return 0.0;
        }
        let total = self.df + t2;
        0.5 * beta_i(0.5 * self.df, 0.5, self.df / total, t2 / total)
    }
}

impl Continuous for StudentT {
    fn pdf(&self, x: f64) -> f64 {
        let v = self.df;
        (ln_gamma(f64::midpoint(v, 1.0))
            - ln_gamma(0.5 * v)
            - f64::midpoint(v, 1.0) * (x * x / v).ln_1p())
        .exp()
            / (v * PI).sqrt()
    }

    fn cdf(&self, x: f64) -> f64 {
        if x > 0.0 { 1.0 - self.tail(x) } else { self.tail(x) }
    }

    fn sf(&self, x: f64) -> f64 {
        self.cdf(-x)
    }

    #[expect(clippy::float_cmp, reason = "sannsynlighetene 0, 1/2 og 1 er eksakte kanttilfeller")]
    fn inverse_cdf(&self, p: f64) -> Option<f64> {
        if !probability(p) {
            return None;
        }
        if p == 0.0 || p == 1.0 {
            return Some(if p == 0.0 { f64::NEG_INFINITY } else { f64::INFINITY });
        }
        if p == 0.5 {
            return Some(0.0);
        }
        let x = upper_quantile(self, p.min(1.0 - p));
        Some(if p > 0.5 { x } else { -x })
    }

    /// NaN når forventningen ikke finnes (`df ≤ 1`).
    fn mean(&self) -> f64 {
        if self.df > 1.0 { 0.0 } else { f64::NAN }
    }

    fn variance(&self) -> f64 {
        if self.df > 2.0 {
            self.df / (self.df - 2.0)
        } else if self.df > 1.0 {
            f64::INFINITY
        } else {
            f64::NAN
        }
    }
}

/// Kjikvadratfordeling med `df > 0` frihetsgrader.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ChiSquared {
    df: f64,
}

impl ChiSquared {
    pub fn new(df: f64) -> Option<Self> {
        (positive(df) && df <= 1e9).then_some(Self { df })
    }
}

impl Continuous for ChiSquared {
    #[expect(clippy::float_cmp, reason = "to frihetsgrader har en egen formel")]
    fn pdf(&self, x: f64) -> f64 {
        let half = 0.5 * self.df;
        if x < 0.0 || x == f64::INFINITY {
            0.0
        } else if x == 0.0 {
            if self.df < 2.0 {
                f64::INFINITY
            } else if self.df == 2.0 {
                0.5
            } else {
                0.0
            }
        } else {
            ((half - 1.0) * x.ln() - 0.5 * x - half * std::f64::consts::LN_2 - ln_gamma(half)).exp()
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        gamma_pq(0.5 * self.df, 0.5 * x).0
    }

    fn sf(&self, x: f64) -> f64 {
        gamma_pq(0.5 * self.df, 0.5 * x).1
    }

    #[expect(clippy::float_cmp, reason = "sannsynlighetene 0 og 1 er eksakte kanttilfeller")]
    fn inverse_cdf(&self, p: f64) -> Option<f64> {
        if !probability(p) {
            return None;
        }
        if p == 0.0 || p == 1.0 {
            return Some(if p == 0.0 { 0.0 } else { f64::INFINITY });
        }
        // Bruker halesannsynligheten for p > 1/2.
        let below = |x: f64| if p <= 0.5 { self.cdf(x) < p } else { self.sf(x) > 1.0 - p };
        Some(bisect_up(0.0, below))
    }

    fn mean(&self) -> f64 {
        self.df
    }

    fn variance(&self) -> f64 {
        2.0 * self.df
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    #[test]
    fn normal() {
        let n = Normal::standard();
        near(n.cdf(1.96), 0.975_002_104_851_779_5, 1e-14);
        near(n.cdf(0.0), 0.5, 1e-16);
        near(n.cdf(-1.0), 0.158_655_253_931_457_05, 1e-15);
        near(n.pdf(0.0), 0.398_942_280_401_432_7, 1e-15);
        near(n.inverse_cdf(0.975).unwrap(), 1.959_963_984_540_054, 1e-12);
        near(n.inverse_cdf(1e-10).unwrap(), -6.361_340_902_404_056, 1e-10);
        near(n.between(-1.0, 1.0), 0.682_689_492_137_085_9, 1e-14);
        assert!(n.between(8.0, 9.0) > 6.2e-16);
        for p in [1e-12, 0.01, 0.3, 0.5, 0.8, 0.999_999] {
            near(n.cdf(n.inverse_cdf(p).unwrap()) / p, 1.0, 1e-11);
        }
        let n = Normal::new(100.0, 15.0).unwrap();
        near(n.cdf(130.0), 0.977_249_868_051_820_8, 1e-14);
        assert_eq!(n.inverse_cdf(1.5), None);
        assert_eq!(n.inverse_cdf(1.0), Some(f64::INFINITY));
        assert!(Normal::new(0.0, 0.0).is_none());
    }

    #[test]
    fn binomial() {
        let b = Binomial::new(10, 0.5).unwrap();
        near(b.pmf(5), 252.0 / 1024.0, 1e-14);
        near(b.cdf(3), 176.0 / 1024.0, 1e-14);
        near(b.between(4, 6), 672.0 / 1024.0, 1e-13);
        assert_eq!(b.inverse_cdf(0.5), Some(5));
        assert_eq!(b.inverse_cdf(176.0 / 1024.0), Some(3));
        assert_eq!(b.inverse_cdf(1.0), Some(10));
        assert_eq!((b.pmf(11), b.cdf(-1), b.mean(), b.variance()), (0.0, 0.0, 5.0, 2.5));
        let b = Binomial::new(5, 1.0).unwrap();
        assert_eq!((b.pmf(5), b.cdf(4)), (1.0, 0.0));
        let b = Binomial::new(1000, 0.3).unwrap();
        let summed: f64 = (0..=290).map(|k| b.pmf(k)).sum();
        near(b.cdf(290), summed, 1e-10);
        assert!(Binomial::new(3, 1.2).is_none());
    }

    #[test]
    fn hypergeometric() {
        // Fem kort fra en stokk: antall hjerter.
        let h = Hypergeometric::new(52, 13, 5).unwrap();
        near(h.pmf(2), 78.0 * 9139.0 / 2_598_960.0, 1e-13);
        near((0..=5).map(|k| h.pmf(k)).sum::<f64>(), 1.0, 1e-12);
        near(h.cdf(4), 1.0 - 1287.0 / 2_598_960.0, 1e-13);
        near(h.mean(), 1.25, 1e-15);
        assert_eq!(h.inverse_cdf(0.5), Some(1));
        let h = Hypergeometric::new(10, 8, 5).unwrap();
        assert_eq!(h.support(), (3, Some(5)));
        assert!(Hypergeometric::new(10, 11, 1).is_none());
    }

    #[test]
    fn poisson() {
        let d = Poisson::new(3.0).unwrap();
        near(d.pmf(2), 4.5 * (-3.0f64).exp(), 1e-15);
        near(d.cdf(4), 0.815_263_244_523_772_2, 1e-14);
        assert_eq!(d.inverse_cdf(0.5), Some(3));
        assert_eq!(d.inverse_cdf(1.0), None);
        assert_eq!(d.inverse_cdf(0.0), Some(0));
    }

    #[test]
    fn uniform_and_exponential() {
        let u = Uniform::new(2.0, 6.0).unwrap();
        assert_eq!((u.pdf(3.0), u.cdf(3.0), u.mean()), (0.25, 0.25, 4.0));
        assert_eq!(u.inverse_cdf(0.75), Some(5.0));
        let e = Exponential::new(2.0).unwrap();
        near(e.cdf(1.0), 1.0 - (-2.0f64).exp(), 1e-15);
        near(e.inverse_cdf(0.5).unwrap(), std::f64::consts::LN_2 / 2.0, 1e-15);
    }

    #[test]
    fn student_t() {
        let t = StudentT::new(10.0).unwrap();
        near(t.inverse_cdf(0.975).unwrap(), 2.228_138_851_986_27, 1e-10);
        near(t.inverse_cdf(0.025).unwrap(), -2.228_138_851_986_27, 1e-10);
        near(t.cdf(0.0), 0.5, 1e-15);
        near(t.cdf(1e-6), 0.5 + t.pdf(0.0) * 1e-6, 1e-12);
        // df = 1 er Cauchy.
        let c = StudentT::new(1.0).unwrap();
        near(c.cdf(1.0), 0.75, 1e-14);
        near(c.pdf(0.0), 1.0 / PI, 1e-14);
        near(StudentT::new(1e8).unwrap().cdf(1.96), 0.975_002_1, 1e-7);
    }

    #[test]
    fn chi_squared() {
        let c = ChiSquared::new(1.0).unwrap();
        near(c.inverse_cdf(0.95).unwrap(), 3.841_458_820_694_124, 1e-10);
        let c = ChiSquared::new(10.0).unwrap();
        near(c.inverse_cdf(0.95).unwrap(), 18.307_038_053_275_146, 1e-9);
        let c = ChiSquared::new(2.0).unwrap();
        near(c.cdf(3.0), 1.0 - (-1.5f64).exp(), 1e-14);
        near(c.pdf(3.0), 0.5 * (-1.5f64).exp(), 1e-14);
        near(c.sf(c.inverse_cdf(0.999_999).unwrap()), 1e-6, 1e-15);
        assert_eq!(c.cdf(-1.0), 0.0);
    }

    #[test]
    fn densities_integrate_to_cdf() {
        let list: [&dyn Continuous; 3] = [
            &Normal::new(1.0, 2.0).unwrap(),
            &StudentT::new(5.0).unwrap(),
            &ChiSquared::new(4.0).unwrap(),
        ];
        for d in list {
            let r = crate::quadrature::checked(&|x| d.pdf(x), 0.5, 4.0, Default::default(), false)
                .unwrap();
            near(r, d.between(0.5, 4.0), 1e-9);
        }
    }
}
