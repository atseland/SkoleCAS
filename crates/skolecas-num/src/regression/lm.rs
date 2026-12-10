//! Levenberg–Marquardt for ikke-lineære minste kvadrater med noen få parametre.

use super::{Points, least_squares};

/// Summen av kvadrerte avvik mellom modellen med parametrene `p` og punktene.
pub(super) fn squared_error<const N: usize>(
    p: &[f64; N],
    points: &Points,
    model: &impl Fn(&[f64; N], f64) -> f64,
) -> f64 {
    points.iter().map(|q| (q.1 - model(p, q.0)).powi(2)).sum()
}

/// Tilpass parametrene i `model` til punktene, fra startverdiene `p`. `gradient` gir de deriverte
/// av modellen med hensyn på hver parameter i en x-verdi. Gir parametrene og summen av kvadrerte
/// avvik; et steg som ikke gjør avviket mindre, tas ikke.
pub(super) fn levenberg_marquardt<const N: usize>(
    mut p: [f64; N],
    points: &Points,
    model: impl Fn(&[f64; N], f64) -> f64,
    gradient: impl Fn(&[f64; N], f64) -> [f64; N],
) -> ([f64; N], f64) {
    let mut error = squared_error(&p, points, &model);
    let mut damping = 1e-3_f64;
    for _ in 0..200 {
        let jacobian: Vec<[f64; N]> = points.iter().map(|q| gradient(&p, q.0)).collect();
        let norms: [f64; N] = std::array::from_fn(|k| {
            jacobian.iter().map(|row| row[k] * row[k]).sum::<f64>().sqrt().max(1e-12)
        });
        let rows = points.len();
        // Det dempede systemet løses som et utvidet minste kvadraters problem.
        let columns = (0..N)
            .map(|k| {
                let mut column: Vec<f64> = jacobian.iter().map(|row| row[k] / norms[k]).collect();
                column.extend((0..N).map(|j| if j == k { damping.sqrt() } else { 0.0 }));
                column
            })
            .collect();
        let mut target: Vec<f64> = points.iter().map(|q| q.1 - model(&p, q.0)).collect();
        target.resize(rows + N, 0.0);
        let Some(step) = least_squares(columns, target) else { break };
        let next: [f64; N] = std::array::from_fn(|k| p[k] + step[k] / norms[k]);
        let next_error = squared_error(&next, points, &model);
        if next_error < error {
            let gain = error - next_error;
            (p, error) = (next, next_error);
            damping = (damping * 0.3).max(1e-12);
            if gain <= 1e-15 * error {
                break;
            }
        } else {
            damping *= 8.0;
            if damping > 1e12 {
                break;
            }
        }
    }
    (p, error)
}
