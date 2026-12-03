//! Statistisk inferens: hypotesetester og konfidensintervaller.
//!
//! Funksjonene gir `None` for ugyldige inndata. Konfidensintervallene er tosidige.

use crate::{ChiSquared, Continuous, Normal, StudentT, sum};

/// Retningen på den alternative hypotesen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternative {
    /// H₁: parameteren er ulik verdien i H₀.
    TwoSided,
    /// H₁: parameteren er mindre.
    Less,
    /// H₁: parameteren er større.
    Greater,
}

/// Resultatet av en test for én parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Test {
    pub statistic: f64,
    /// Frihetsgrader for t-testene.
    pub df: Option<f64>,
    pub p_value: f64,
    /// Punktestimatet intervallet er bygget rundt.
    pub estimate: f64,
    /// Standardfeilen i konfidensintervallet.
    pub standard_error: f64,
    pub interval: (f64, f64),
}

/// Resultatet av en kjikvadrattest.
#[derive(Debug, Clone, PartialEq)]
pub struct ChiTest {
    pub statistic: f64,
    pub df: f64,
    pub p_value: f64,
    /// Forventede frekvenser, rad for rad (én rad for tilpasningstesten).
    pub expected: Vec<Vec<f64>>,
}

fn p_value(d: &dyn Continuous, statistic: f64, alternative: Alternative) -> f64 {
    match alternative {
        Alternative::TwoSided => (2.0 * d.sf(statistic.abs())).min(1.0),
        Alternative::Less => d.cdf(statistic),
        Alternative::Greater => d.sf(statistic),
    }
}

fn valid_level(level: f64) -> bool {
    level > 0.0 && level < 1.0
}

fn around(estimate: f64, quantile: f64, standard_error: f64) -> (f64, f64) {
    (estimate - quantile * standard_error, estimate + quantile * standard_error)
}

/// z-test for forventningen når standardavviket `sigma` er kjent.
pub fn z_test(
    mean: f64,
    sigma: f64,
    n: u64,
    mu0: f64,
    alternative: Alternative,
    level: f64,
) -> Option<Test> {
    let ok = mean.is_finite() && mu0.is_finite() && sigma > 0.0 && sigma.is_finite();
    if !ok || n == 0 || !valid_level(level) {
        return None;
    }
    let standard_error = sigma / (n as f64).sqrt();
    let statistic = (mean - mu0) / standard_error;
    let normal = Normal::standard();
    let quantile = normal.inverse_cdf(0.5 + level / 2.0)?;
    Some(Test {
        statistic,
        df: None,
        p_value: p_value(&normal, statistic, alternative),
        estimate: mean,
        standard_error,
        interval: around(mean, quantile, standard_error),
    })
}

/// Felles for t-testene: `estimate` mot `null` med standardfeil og frihetsgrader.
fn t_from(
    estimate: f64,
    null: f64,
    standard_error: f64,
    df: f64,
    alternative: Alternative,
    level: f64,
) -> Option<Test> {
    if !(standard_error > 0.0 && standard_error.is_finite() && estimate.is_finite()) {
        return None;
    }
    let t = StudentT::new(df)?;
    let statistic = (estimate - null) / standard_error;
    let quantile = t.inverse_cdf(0.5 + level / 2.0)?;
    Some(Test {
        statistic,
        df: Some(df),
        p_value: p_value(&t, statistic, alternative),
        estimate,
        standard_error,
        interval: around(estimate, quantile, standard_error),
    })
}

/// t-test for forventningen med empirisk standardavvik `s` fra `n ≥ 2` målinger.
pub fn t_test(
    mean: f64,
    s: f64,
    n: u64,
    mu0: f64,
    alternative: Alternative,
    level: f64,
) -> Option<Test> {
    if n < 2 || s < 0.0 || !mu0.is_finite() || !valid_level(level) {
        return None;
    }
    t_from(mean, mu0, s / (n as f64).sqrt(), (n - 1) as f64, alternative, level)
}

/// Welchs t-test for forskjellen μ₁ − μ₂ mellom to uavhengige utvalg (H₀: forskjellen er 0).
/// Hvert utvalg gis som `(gjennomsnitt, standardavvik, antall)`.
pub fn welch_test(
    first: (f64, f64, u64),
    second: (f64, f64, u64),
    alternative: Alternative,
    level: f64,
) -> Option<Test> {
    let part = |(mean, s, n): (f64, f64, u64)| {
        (n >= 2 && s >= 0.0 && mean.is_finite()).then(|| (mean, s * s / n as f64, (n - 1) as f64))
    };
    let (m1, v1, df1) = part(first)?;
    let (m2, v2, df2) = part(second)?;
    if !valid_level(level) {
        return None;
    }
    // Welch–Satterthwaite.
    let df = (v1 + v2).powi(2) / (v1 * v1 / df1 + v2 * v2 / df2);
    t_from(m1 - m2, 0.0, (v1 + v2).sqrt(), df, alternative, level)
}

/// z-test for én andel. Teststatistikken bruker standardfeilen under H₀ (`p0`), mens
/// konfidensintervallet bruker den estimerte andelen og holdes innenfor `[0, 1]`.
pub fn proportion_test(
    successes: u64,
    n: u64,
    p0: f64,
    alternative: Alternative,
    level: f64,
) -> Option<Test> {
    if n == 0 || successes > n || !(p0 > 0.0 && p0 < 1.0) || !valid_level(level) {
        return None;
    }
    let size = n as f64;
    let estimate = successes as f64 / size;
    let statistic = (estimate - p0) / (p0 * (1.0 - p0) / size).sqrt();
    let standard_error = (estimate * (1.0 - estimate) / size).sqrt();
    let normal = Normal::standard();
    let (low, high) = around(estimate, normal.inverse_cdf(0.5 + level / 2.0)?, standard_error);
    Some(Test {
        statistic,
        df: None,
        p_value: p_value(&normal, statistic, alternative),
        estimate,
        standard_error,
        interval: (low.max(0.0), high.min(1.0)),
    })
}

fn frequencies(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v >= 0.0)
}

fn chi(observed: &[Vec<f64>], expected: Vec<Vec<f64>>, df: f64) -> Option<ChiTest> {
    let terms: Vec<f64> = observed
        .iter()
        .flatten()
        .zip(expected.iter().flatten())
        .map(|(o, e)| (o - e).powi(2) / e)
        .collect();
    let statistic = sum(&terms);
    let p_value = ChiSquared::new(df)?.sf(statistic);
    statistic.is_finite().then_some(ChiTest { statistic, df, p_value, expected })
}

/// Tilpasningstest. `weights` er forventet fordeling som andeler, forholdstall eller antall; de
/// skaleres til summen av de observerte.
pub fn chi_squared_fit(observed: &[f64], weights: &[f64]) -> Option<ChiTest> {
    if observed.len() < 2 || observed.len() != weights.len() {
        return None;
    }
    if !frequencies(observed) || !weights.iter().all(|w| w.is_finite() && *w > 0.0) {
        return None;
    }
    let (total, weight) = (sum(observed), sum(weights));
    if total <= 0.0 {
        return None;
    }
    let expected = weights.iter().map(|w| total * w / weight).collect();
    chi(&[observed.to_vec()], vec![expected], (observed.len() - 1) as f64)
}

/// Uavhengighetstest for en krysstabell med minst to rader og to kolonner. Ingen rad eller
/// kolonne kan summere til null.
pub fn chi_squared_independence(table: &[Vec<f64>]) -> Option<ChiTest> {
    let columns = table.first()?.len();
    if table.len() < 2 || columns < 2 || table.iter().any(|r| r.len() != columns || !frequencies(r))
    {
        return None;
    }
    let rows: Vec<f64> = table.iter().map(|r| sum(r)).collect();
    let column_sums: Vec<f64> =
        (0..columns).map(|j| table.iter().map(|r| r[j]).sum::<f64>()).collect();
    if rows.iter().chain(&column_sums).any(|s| *s <= 0.0) {
        return None;
    }
    let total = sum(&rows);
    let expected =
        rows.iter().map(|r| column_sums.iter().map(|c| r * c / total).collect()).collect();
    chi(table, expected, ((table.len() - 1) * (columns - 1)) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    #[test]
    fn z() {
        // z = 1,959964 gir tosidig p = 0,05.
        let r = z_test(1.959_963_984_540_054, 1.0, 1, 0.0, Alternative::TwoSided, 0.95).unwrap();
        near(r.p_value, 0.05, 1e-12);
        near(r.interval.0, 0.0, 1e-11);
        near(r.interval.1, 2.0 * 1.959_963_984_540_054, 1e-11);
        let r = z_test(52.0, 10.0, 25, 50.0, Alternative::Greater, 0.95).unwrap();
        near(r.statistic, 1.0, 1e-14);
        near(r.p_value, 0.158_655_253_931_457_05, 1e-13);
        assert!(z_test(0.0, 0.0, 1, 0.0, Alternative::Less, 0.95).is_none());
    }

    #[test]
    fn t() {
        // Data {0, 2}: gjennomsnitt 1, s = √2, t = 1 med én frihetsgrad (Cauchy): p = 0,5.
        let r = t_test(1.0, 2f64.sqrt(), 2, 0.0, Alternative::TwoSided, 0.95).unwrap();
        near(r.statistic, 1.0, 1e-14);
        assert_eq!(r.df, Some(1.0));
        near(r.p_value, 0.5, 1e-13);
        // Kritisk verdi for 10 frihetsgrader.
        let t = 2.228_138_851_986_27;
        let r = t_test(t, 11f64.sqrt(), 11, 0.0, Alternative::TwoSided, 0.95).unwrap();
        near(r.p_value, 0.05, 1e-10);
        near(r.interval.0, 0.0, 1e-9);
        let less = t_test(t, 11f64.sqrt(), 11, 0.0, Alternative::Less, 0.95).unwrap();
        near(less.p_value, 0.975, 1e-10);
        assert!(t_test(1.0, 0.0, 5, 0.0, Alternative::Less, 0.95).is_none());
        assert!(t_test(1.0, 1.0, 1, 0.0, Alternative::Less, 0.95).is_none());
    }

    #[test]
    fn welch() {
        // Like store utvalg med lik spredning: df = 2(n − 1).
        let r = welch_test((3.0, 2.0, 8), (1.0, 2.0, 8), Alternative::TwoSided, 0.95).unwrap();
        near(r.statistic, 2.0, 1e-14);
        near(r.df.unwrap(), 14.0, 1e-12);
        near(r.estimate, 2.0, 1e-15);
        // Ulik spredning gir færre frihetsgrader, regnet for hånd:
        // v1 = 16/5, v2 = 1/10, df = 3,3² / (3,2²/4 + 0,1²/9).
        let r = welch_test((0.0, 4.0, 5), (0.0, 1.0, 10), Alternative::TwoSided, 0.95).unwrap();
        near(r.df.unwrap(), 10.89 / (2.56 + 0.01 / 9.0), 1e-12);
        near(r.p_value, 1.0, 1e-15);
    }

    #[test]
    fn proportion() {
        let r = proportion_test(60, 100, 0.5, Alternative::TwoSided, 0.95).unwrap();
        near(r.statistic, 2.0, 1e-13);
        near(r.p_value, 0.045_500_263_896_358_4, 1e-12);
        let half = 1.959_963_984_540_054 * (0.6 * 0.4 / 100.0f64).sqrt();
        near(r.interval.0, 0.6 - half, 1e-12);
        near(r.interval.1, 0.6 + half, 1e-12);
        let r = proportion_test(0, 10, 0.5, Alternative::Less, 0.95).unwrap();
        assert_eq!(r.interval, (0.0, 0.0));
        assert!(proportion_test(11, 10, 0.5, Alternative::Less, 0.95).is_none());
    }

    #[test]
    fn chi_squared_tests() {
        let r = chi_squared_fit(&[10.0, 20.0, 30.0], &[1.0, 1.0, 1.0]).unwrap();
        near(r.statistic, 10.0, 1e-13);
        // To frihetsgrader: p = e^(−χ²/2).
        near(r.p_value, (-5.0f64).exp(), 1e-14);
        assert_eq!(r.expected, vec![vec![20.0, 20.0, 20.0]]);
        let r = chi_squared_independence(&[vec![10.0, 20.0], vec![20.0, 10.0]]).unwrap();
        near(r.statistic, 20.0 / 3.0, 1e-13);
        assert_eq!(r.df, 1.0);
        assert_eq!(r.expected, vec![vec![15.0, 15.0], vec![15.0, 15.0]]);
        // Én frihetsgrad: p = 2·P(Z > √χ²).
        near(r.p_value, 2.0 * Normal::standard().sf((20.0f64 / 3.0).sqrt()), 1e-13);
        assert!(chi_squared_independence(&[vec![0.0, 0.0], vec![1.0, 2.0]]).is_none());
        assert!(chi_squared_fit(&[1.0], &[1.0]).is_none());
    }
}
