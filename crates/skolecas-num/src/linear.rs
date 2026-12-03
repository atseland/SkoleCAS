//! Gauss–Jordan-eliminasjon. Skjelettet her er det eneste; regnemåten (eksakte brøker, symbolske
//! uttrykk eller flyttall) velger pivotrad og regner på radene gjennom [`Elimination`].

/// Regnemåten i en eliminasjon.
pub trait Elimination {
    type Entry;
    type Error;

    /// Raden fra `from` og nedover det skal pivoteres på i `column`, eller `None` når kolonnen
    /// ikke har noen.
    fn pivot(&mut self, rows: &[Vec<Self::Entry>], from: usize, column: usize) -> Option<usize>;

    /// To rader byttet plass.
    fn swapped(&mut self) {}

    /// Gjør pivotraden klar, f.eks. ved å dele den med pivoten.
    fn normalize(&mut self, _row: &mut [Self::Entry], _column: usize) -> Result<(), Self::Error> {
        Ok(())
    }

    /// Fjern `column` fra `row` ved hjelp av pivotraden.
    fn eliminate(
        &mut self,
        row: &mut [Self::Entry],
        pivot: &[Self::Entry],
        column: usize,
    ) -> Result<(), Self::Error>;

    /// En kolonne er ferdig.
    fn pivoted(&mut self, _rows: &[Vec<Self::Entry>]) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Eliminer de første `columns` kolonnene av `rows`, både over og under pivotene. Gir
/// pivotkolonnene; pivot nummer `i` står i rad `i`.
pub fn gauss_jordan<E: Elimination>(
    rows: &mut [Vec<E::Entry>],
    columns: usize,
    rules: &mut E,
) -> Result<Vec<usize>, E::Error> {
    let mut pivots = Vec::new();
    for column in 0..columns.min(rows.first().map_or(0, Vec::len)) {
        let r = pivots.len();
        if r == rows.len() {
            break;
        }
        let Some(p) = rules.pivot(rows, r, column) else { continue };
        if p != r {
            rows.swap(r, p);
            rules.swapped();
        }
        rules.normalize(&mut rows[r], column)?;
        let pivot = std::mem::take(&mut rows[r]);
        let done = (0..rows.len())
            .filter(|&i| i != r)
            .try_for_each(|i| rules.eliminate(&mut rows[i], &pivot, column));
        rows[r] = pivot;
        done?;
        rules.pivoted(rows)?;
        pivots.push(column);
    }
    Ok(pivots)
}

/// Flyttall med største pivot. En pivot under `1e-14` regnes som null.
struct Float;

impl Elimination for Float {
    type Entry = f64;
    type Error = std::convert::Infallible;

    fn pivot(&mut self, rows: &[Vec<f64>], from: usize, column: usize) -> Option<usize> {
        let p = (from..rows.len())
            .max_by(|&i, &j| rows[i][column].abs().total_cmp(&rows[j][column].abs()))?;
        let size = rows[p][column].abs();
        (size >= 1e-14 && size.is_finite()).then_some(p)
    }

    fn eliminate(
        &mut self,
        row: &mut [f64],
        pivot: &[f64],
        column: usize,
    ) -> Result<(), Self::Error> {
        let factor = row[column] / pivot[column];
        for (value, p) in row.iter_mut().zip(pivot).skip(column) {
            *value -= factor * p;
        }
        Ok(())
    }
}

/// Løsningen av et kvadratisk system gitt som totalmatrise, eller `None` når det er (nær)
/// singulært.
pub fn solve_dense(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = rows.len();
    let Ok(pivots) = gauss_jordan(&mut rows, n, &mut Float);
    (pivots.len() == n).then(|| (0..n).map(|i| rows[i][n] / rows[i][i]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_systems_are_solved() {
        let mut state = 1_u64;
        let mut next = || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((state >> 33) % 2001) as f64 / 100.0 - 10.0
        };
        for n in 1..=5 {
            for _ in 0..300 {
                let rows: Vec<Vec<f64>> =
                    (0..n).map(|_| (0..=n).map(|_| next()).collect()).collect();
                let Some(x) = solve_dense(rows.clone()) else { continue };
                for row in &rows {
                    let sum: f64 = row.iter().zip(&x).map(|(a, x)| a * x).sum();
                    let size: f64 = row.iter().zip(&x).map(|(a, x)| (a * x).abs()).sum();
                    assert!((sum - row[n]).abs() <= 1e-7 * size.max(1.0), "{rows:?} {x:?}");
                }
            }
        }
    }

    #[test]
    fn singular_systems_are_refused() {
        assert_eq!(solve_dense(vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0]]), None);
        assert_eq!(solve_dense(vec![vec![0.0, 1.0]]), None);
        assert_eq!(solve_dense(vec![vec![2.0, 1.0]]), Some(vec![0.5]));
    }
}
