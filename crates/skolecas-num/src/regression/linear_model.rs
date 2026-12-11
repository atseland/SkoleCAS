//! Modeller som er lineære i konstantene: `y = f₀(x) + Σ c_k·g_k(x)`, som `a·x² + b·ln(x) + c`.
//! Den som kaller, regner ut `f₀` og hver `g_k` i datapunktene; her løses konstantene direkte med
//! minste kvadrater.

use super::{Points, RegressionError, check, least_squares};

/// Konstantene `c_k` som gjør `Σ (y − offset − Σ c_k·columns[k])²` minst. `offset[i]` og
/// `columns[k][i]` er verdiene i punkt nr. `i`. Krever minst like mange ulike x-verdier som
/// konstanter, og at ingen kolonne er en kombinasjon av de andre ([`RegressionError::Dependent`]).
pub fn linear_model(
    points: &Points,
    offset: &[f64],
    columns: &[Vec<f64>],
) -> Result<Vec<f64>, RegressionError> {
    check(points, columns.len().max(1))?;
    let values = offset.iter().chain(columns.iter().flatten());
    if values.clone().any(|v| !v.is_finite()) {
        return Err(RegressionError::NotFinite);
    }
    // Kolonnene skaleres til lengde 1, så grensen for «avhengig» blir relativ.
    let norms: Vec<f64> =
        columns.iter().map(|c| c.iter().map(|v| v * v).sum::<f64>().sqrt()).collect();
    if norms.contains(&0.0) {
        return Err(RegressionError::Dependent);
    }
    let scaled = columns.iter().zip(&norms).map(|(c, n)| c.iter().map(|v| v / n).collect());
    let target = points.iter().zip(offset).map(|(p, o)| p.1 - o).collect();
    let solved = least_squares(scaled.collect(), target).ok_or(RegressionError::Dependent)?;
    Ok(solved.iter().zip(&norms).map(|(c, n)| c / n).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_constants() {
        // y = 2x² − 3·ln x + 0,5
        let points: Vec<_> = [1.0, 2.0, 3.0, 5.0, 8.0]
            .iter()
            .map(|&x: &f64| (x, 2.0 * x * x - 3.0 * x.ln() + 0.5))
            .collect();
        let columns = vec![
            points.iter().map(|p| p.0 * p.0).collect(),
            points.iter().map(|p| p.0.ln()).collect(),
            vec![1.0; points.len()],
        ];
        let c = linear_model(&points, &[0.0; 5], &columns).unwrap();
        for (got, want) in c.iter().zip([2.0, -3.0, 0.5]) {
            assert!((got - want).abs() < 1e-10, "{got} != {want}");
        }
    }

    #[test]
    fn fixed_part_is_subtracted() {
        // y = x³ + k·x, der x³ står uten konstant.
        let points: Vec<_> =
            (1..6).map(|i| (f64::from(i), f64::from(i * i * i) + 4.0 * f64::from(i))).collect();
        let offset: Vec<f64> = points.iter().map(|p| p.0.powi(3)).collect();
        let c = linear_model(&points, &offset, &[points.iter().map(|p| p.0).collect()]).unwrap();
        assert!((c[0] - 4.0).abs() < 1e-12);
    }

    #[test]
    fn errors() {
        let points = [(1.0, 1.0), (2.0, 3.0), (3.0, 2.0)];
        let x: Vec<f64> = points.iter().map(|p| p.0).collect();
        // (a + b)·x: to like kolonner.
        assert_eq!(
            linear_model(&points, &[0.0; 3], &[x.clone(), x.clone()]),
            Err(RegressionError::Dependent)
        );
        // Fire konstanter, tre punkter.
        let four = vec![x.clone(), x.clone(), x.clone(), x.clone()];
        assert_eq!(linear_model(&points, &[0.0; 3], &four), Err(RegressionError::TooFewPoints));
        assert_eq!(
            linear_model(&points, &[0.0; 3], &[vec![1.0, f64::NAN, 2.0]]),
            Err(RegressionError::NotFinite)
        );
    }
}
