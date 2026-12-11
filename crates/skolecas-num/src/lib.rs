//! Numerikk: funksjonssampling, implisitte kurver, rotsøk ([`search`]), integrasjon
//! ([`quadrature`]), grenseanslag ([`limit`]), regresjon og sannsynlighet. Bygger bare på `skolecas-expr`; den symbolske
//! motoren bygger på denne craten.
// unwrap/expect bare i src, ikke i hjelpekode under tests/ og examples/ (S13, orkestratorens forslag).
#![warn(clippy::unwrap_used, clippy::expect_used)]

mod dist;
mod func;
mod implicit;
pub mod limit;
pub mod linear;
mod ode;
pub mod quadrature;
mod regression;
mod sample;
pub mod search;
mod special;
mod stats;
mod viewport;

pub use dist::{
    Binomial, ChiSquared, Continuous, Discrete, Exponential, Hypergeometric, Normal, Poisson,
    StudentT, Uniform,
};
pub use implicit::implicit_curve;
pub use ode::{Effort, slope_field, solve_ivp, solve_path};
pub use regression::{
    Curve, Fit, Polynomial, RegressionError, exponential_least_squares, exponential_regression,
    inverse_proportional_regression, linear_model, linear_regression, logarithmic_regression,
    logistic_regression, natural_exponential_least_squares, natural_exponential_regression,
    polynomial_regression, power_least_squares, power_regression, proportional_regression,
    r_squared, sine_regression,
};
pub use sample::{Polyline, sample_function, sample_parametric};
pub use search::{Roots, roots_in_checked};
pub use stats::{
    Bin, Quartiles, RunningSum, histogram_equal_width, maximum, mean, median, median_by,
    median_places, minimum, product, quartile_halves, quartiles, quartiles_by, stddev_population,
    stddev_sample, sum, summarize, variance_population, variance_sample,
};
pub use viewport::Viewport;

mod commands;
pub mod exact;
mod inference;

pub use commands::{DistributionCommand, distribution_command, distribution_command_names};
pub use inference::{
    Alternative, ChiTest, Test, chi_squared_fit, chi_squared_independence, proportion_test, t_test,
    welch_test, z_test,
};
pub use skolecas_expr::commands::Distribution as DistributionFamily;

/// `n` jevnt fordelte verdier fra og med `start` til og med `end`.
pub fn linspace(start: f64, end: f64, n: usize) -> Vec<f64> {
    match n {
        0 => Vec::new(),
        1 => vec![start],
        _ => {
            let last = (n - 1) as f64;
            (0..n).map(|i| start + (end - start) * (i as f64 / last)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_both_ends() {
        assert_eq!(linspace(0.0, 1.0, 3), vec![0.0, 0.5, 1.0]);
    }

    #[test]
    fn small_counts() {
        assert!(linspace(0.0, 1.0, 0).is_empty());
        assert_eq!(linspace(2.0, 3.0, 1), vec![2.0]);
    }
}
