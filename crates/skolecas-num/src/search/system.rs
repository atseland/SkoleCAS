//! Newtons metode for et kvadratisk likningssystem, fra et rutenett av startpunkter.

/// Startverdier for hver ukjent.
const SEEDS: [f64; 6] = [0.5, -0.7, 2.1, -3.3, 7.9, -11.0];
/// Flest løsninger som samles opp.
const MAX_SOLUTIONS: usize = 20;

/// Løsningene søket finner av `eval(p) = 0`, med `n` ukjente og `n` likninger, sortert.
pub fn newton_system<E>(
    n: usize,
    eval: impl Fn(&[f64]) -> Result<Vec<f64>, E>,
) -> Result<Vec<Vec<f64>>, E> {
    let mut found: Vec<Vec<f64>> = Vec::new();
    for index in 0..SEEDS.len().pow(n as u32) {
        let mut p: Vec<f64> =
            (0..n).map(|i| SEEDS[index / SEEDS.len().pow(i as u32) % SEEDS.len()]).collect();
        for _ in 0..60 {
            let value = eval(&p)?;
            let mut jacobian = vec![vec![0.0; n + 1]; n];
            for k in 0..n {
                let h = 1e-7 * p[k].abs().max(1.0);
                let mut q = p.clone();
                q[k] += h;
                let moved = eval(&q)?;
                for i in 0..n {
                    jacobian[i][k] = (moved[i] - value[i]) / h;
                }
            }
            for i in 0..n {
                jacobian[i][n] = value[i];
            }
            let Some(step) = solve_dense(jacobian) else { break };
            for k in 0..n {
                p[k] -= step[k];
            }
            if !p.iter().all(|v| v.is_finite()) || step.iter().all(|s| s.abs() < 1e-13) {
                break;
            }
        }
        let converged = p.iter().all(|v| v.is_finite()) && eval(&p)?.iter().all(|v| v.abs() < 1e-8);
        let new = !found
            .iter()
            .any(|q| q.iter().zip(&p).all(|(a, b)| (a - b).abs() < 1e-6 * a.abs().max(1.0)));
        if converged && new && found.len() < MAX_SOLUTIONS {
            found.push(p);
        }
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(found)
}

fn solve_dense(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = a.len();
    for col in 0..n {
        let p = (col..n).max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))?;
        if a[p][col].abs() < 1e-14 || !a[p][col].is_finite() {
            return None;
        }
        a.swap(col, p);
        for i in 0..n {
            if i != col {
                let f = a[i][col] / a[col][col];
                for k in col..=n {
                    a[i][k] -= f * a[col][k];
                }
            }
        }
    }
    Some((0..n).map(|i| a[i][n] / a[i][i]).collect())
}
