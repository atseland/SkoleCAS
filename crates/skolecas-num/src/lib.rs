//! Numerikk: funksjonssampling, implisitte kurver, rotfinning, regresjon og sannsynlighet.
//!
//! Foreløpig bare et skall.

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_cas as _;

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
