//! Fordelingene som kommandoer: `Binomisk(n, p, k, kumulativ)`, `Normal(μ, σ, x)`,
//! `InversNormal(μ, σ, p)` … med norske navn og engelske aliaser.
//!
//! Det fjerde (siste) argumentet er valgfritt. Utelates det, gir diskrete fordelinger
//! punktsannsynligheten P(X = k) og kontinuerlige fordelinger den kumulative P(X ≤ x).

use crate::{
    Binomial, ChiSquared, Continuous, Discrete, Exponential, Hypergeometric, Normal, Poisson,
    StudentT, Uniform,
};

/// En fordelingsfamilie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Binomial,
    Hypergeometric,
    Poisson,
    Normal,
    Uniform,
    Exponential,
    StudentT,
    ChiSquared,
}

impl Family {
    /// Alle familiene, i den rekkefølgen de vises.
    pub const ALL: [Family; 8] = [
        Family::Binomial,
        Family::Hypergeometric,
        Family::Poisson,
        Family::Normal,
        Family::Uniform,
        Family::Exponential,
        Family::StudentT,
        Family::ChiSquared,
    ];

    /// Navnet familien har i lagrede dokumenter og mot grensesnittet.
    pub fn id(self) -> &'static str {
        match self {
            Family::Binomial => "binomial",
            Family::Hypergeometric => "hypergeometric",
            Family::Poisson => "poisson",
            Family::Normal => "normal",
            Family::Uniform => "uniform",
            Family::Exponential => "exponential",
            Family::StudentT => "studentT",
            Family::ChiSquared => "chiSquared",
        }
    }

    /// Kommandoen som regner med fordelingen.
    pub fn command(self) -> &'static str {
        let found = FAMILIES.iter().find(|(family, ..)| *family == self);
        found.and_then(|(_, forward, _)| forward.first().copied()).unwrap_or_default()
    }

    /// Antall parametre i fordelingen.
    pub fn parameters(self) -> usize {
        match self {
            Family::Hypergeometric => 3,
            Family::Binomial | Family::Normal | Family::Uniform => 2,
            Family::Poisson | Family::Exponential | Family::StudentT | Family::ChiSquared => 1,
        }
    }

    /// Har fordelingen bare heltallsverdier?
    pub fn discrete(self) -> bool {
        matches!(self, Family::Binomial | Family::Hypergeometric | Family::Poisson)
    }
}

/// En fordelingskommando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistributionCommand {
    family: Family,
    inverse: bool,
}

const FAMILIES: &[(Family, &[&str], &[&str])] = &[
    (Family::Binomial, &["Binomisk", "Binomial"], &["InversBinomisk", "InverseBinomial"]),
    (
        Family::Hypergeometric,
        &["Hypergeometrisk", "Hypergeometric", "HyperGeometric"],
        &["InversHypergeometrisk", "InverseHypergeometric"],
    ),
    (Family::Poisson, &["Poisson"], &["InversPoisson", "InversePoisson"]),
    (Family::Normal, &["Normal", "Normalfordeling"], &["InversNormal", "InverseNormal"]),
    (Family::Uniform, &["Uniform"], &["InversUniform", "InverseUniform"]),
    (
        Family::Exponential,
        &["Eksponential", "Exponential"],
        &["InversEksponential", "InverseExponential"],
    ),
    (Family::StudentT, &["TFordeling", "StudentT"], &["InversT", "InverseT"]),
    (Family::ChiSquared, &["Kjikvadrat", "ChiSquared"], &["InversKjikvadrat", "InverseChiSquared"]),
];

/// Kommandoen med dette navnet.
pub fn distribution_command(name: &str) -> Option<DistributionCommand> {
    FAMILIES.iter().find_map(|(family, forward, inverse)| {
        let found = |inverse| Some(DistributionCommand { family: *family, inverse });
        if forward.contains(&name) {
            found(false)
        } else if inverse.contains(&name) {
            found(true)
        } else {
            None
        }
    })
}

/// Alle kommandonavnene.
pub fn distribution_command_names() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().flat_map(|(_, forward, inverse)| forward.iter().chain(*inverse).copied())
}

/// Heltallet `x` er (med litt slingringsmonn), eller `None`.
fn whole(x: f64) -> Option<i64> {
    let rounded = x.round();
    ((x - rounded).abs() < 1e-9 && rounded.abs() < 1e15).then_some(rounded as i64)
}

fn count(x: f64) -> Option<u64> {
    whole(x).and_then(|v| u64::try_from(v).ok())
}

/// Største heltall ≤ `x`, der verdier rett under et heltall regnes som heltallet.
fn floor(x: f64) -> i64 {
    // Konverteringen metter, så ±∞ blir ytterpunktene.
    (x + 1e-9).floor() as i64
}

fn discrete(d: &impl Discrete, value: f64, cumulative: bool, inverse: bool) -> f64 {
    if inverse {
        return match d.inverse_cdf(value) {
            Some(k) => k as f64,
            None if value == 1.0 => f64::INFINITY,
            None => f64::NAN,
        };
    }
    if value.is_nan() {
        return f64::NAN;
    }
    if cumulative {
        let (min, max) = d.support();
        // Langt ute i halen er svaret kjent, og store `k` skal ikke regnes ut.
        let far = max.map_or_else(|| d.mean() + 50.0 * d.variance().sqrt() + 100.0, |m| m as f64);
        if value >= far {
            1.0
        } else if value < min as f64 - 1e-9 {
            0.0
        } else {
            d.cdf(floor(value))
        }
    } else {
        whole(value).map_or(0.0, |k| d.pmf(k))
    }
}

fn continuous(d: &impl Continuous, value: f64, cumulative: bool, inverse: bool) -> f64 {
    if inverse {
        d.inverse_cdf(value).unwrap_or(f64::NAN)
    } else if value.is_nan() {
        f64::NAN
    } else if cumulative {
        d.cdf(value)
    } else {
        d.pdf(value)
    }
}

impl DistributionCommand {
    /// Passer antallet argumenter?
    pub fn accepts(self, arity: usize) -> bool {
        let base = self.family.parameters() + 1;
        arity == base || (!self.inverse && arity == base + 1)
    }

    /// Plassen (fra 0) til argumentet `kumulativ`, når kommandoen har det.
    pub fn cumulative_position(self) -> Option<usize> {
        (!self.inverse).then(|| self.family.parameters() + 1)
    }

    /// Verdien av kommandoen. Ugyldige parametre gir NaN (udefinert).
    pub fn evaluate(self, args: &[f64]) -> f64 {
        self.try_evaluate(args).unwrap_or(f64::NAN)
    }

    fn try_evaluate(self, args: &[f64]) -> Option<f64> {
        if !self.accepts(args.len()) {
            return None;
        }
        let (parameters, rest) = args.split_at(self.family.parameters());
        let value = rest[0];
        let cumulative = match rest.get(1) {
            Some(flag) if flag.is_nan() => return None,
            Some(flag) => *flag != 0.0,
            None => !self.family.discrete(),
        };
        let inverse = self.inverse;
        // `Hypergeometric::cdf` summerer ledd for ledd; store populasjoner tar for lang tid.
        const MAX_POPULATION: u64 = 1_000_000;
        Some(match (self.family, parameters) {
            (Family::Binomial, &[n, p]) => {
                discrete(&Binomial::new(count(n)?, p)?, value, cumulative, inverse)
            }
            (Family::Hypergeometric, &[population, successes, draws]) => {
                let population = count(population).filter(|n| *n <= MAX_POPULATION)?;
                let d = Hypergeometric::new(population, count(successes)?, count(draws)?)?;
                discrete(&d, value, cumulative, inverse)
            }
            (Family::Poisson, &[lambda]) => {
                discrete(&Poisson::new(lambda)?, value, cumulative, inverse)
            }
            (Family::Normal, &[mu, sigma]) => {
                continuous(&Normal::new(mu, sigma)?, value, cumulative, inverse)
            }
            (Family::Uniform, &[a, b]) => {
                continuous(&Uniform::new(a, b)?, value, cumulative, inverse)
            }
            (Family::Exponential, &[lambda]) => {
                continuous(&Exponential::new(lambda)?, value, cumulative, inverse)
            }
            (Family::StudentT, &[df]) => {
                continuous(&StudentT::new(df)?, value, cumulative, inverse)
            }
            (Family::ChiSquared, &[df]) => {
                continuous(&ChiSquared::new(df)?, value, cumulative, inverse)
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(name: &str, args: &[f64]) -> f64 {
        distribution_command(name).expect(name).evaluate(args)
    }

    #[test]
    fn point_and_cumulative_values() {
        assert!((run("Binomisk", &[10.0, 0.5, 3.0]) - 120.0 / 1024.0).abs() < 1e-14);
        assert!((run("Binomial", &[10.0, 0.5, 3.0, 1.0]) - 0.171875).abs() < 1e-14);
        assert!((run("Binomial", &[10.0, 0.5, 3.0, 0.0]) - 120.0 / 1024.0).abs() < 1e-14);
        assert_eq!(run("Binomial", &[10.0, 0.5, 2.5]), 0.0);
        assert!((run("Normal", &[0.0, 1.0, 1.96]) - 0.975_002_104_851_779_5).abs() < 1e-14);
        assert!((run("Normal", &[0.0, 1.0, 0.0, 0.0]) - 0.398_942_280_401_432_7).abs() < 1e-14);
        assert!((run("InversNormal", &[0.0, 1.0, 0.975]) - 1.959_963_984_540_054).abs() < 1e-11);
        assert_eq!(run("InversBinomisk", &[10.0, 0.5, 0.5]), 5.0);
        assert_eq!(run("Poisson", &[3.0, 1e18, 1.0]), 1.0);
        assert_eq!(run("InversPoisson", &[3.0, 1.0]), f64::INFINITY);
        assert!((run("InversT", &[10.0, 0.975]) - 2.228_138_851_986_27).abs() < 1e-9);
    }

    #[test]
    fn invalid_input_is_undefined() {
        assert!(run("Binomial", &[10.5, 0.5, 3.0]).is_nan());
        assert!(run("Binomial", &[10.0, 1.5, 3.0]).is_nan());
        assert!(run("Normal", &[0.0, -1.0, 3.0]).is_nan());
        assert!(run("InversNormal", &[0.0, 1.0, 2.0]).is_nan());
        assert!(run("Normal", &[0.0, 1.0]).is_nan());
        assert!(distribution_command("Midtpunkt").is_none());
    }

    #[test]
    fn arities() {
        let normal = distribution_command("Normal").unwrap();
        assert!(!normal.accepts(2) && normal.accepts(3) && normal.accepts(4));
        let inverse = distribution_command("InversNormal").unwrap();
        assert!(inverse.accepts(3) && !inverse.accepts(4));
        assert!(distribution_command_names().all(|n| distribution_command(n).is_some()));
    }
}
