//! Området en ulikhet beskriver, som fylte ringer: marsjerende ruter over sannhetsverdien.

use skolecas_expr::{BindVar, Env, Expr, RelOp, eval_f64};

use crate::Viewport;

/// Rutestørrelsen i piksler, og flest ruter i hver retning.
const CELL_PX: f64 = 4.0;
const MAX_CELLS: usize = 320;
const BISECTIONS: u32 = 20;

/// Har ulikheten en streng sammenligning (`<`, `>`, `≠`)? Da hører randen ikke med.
pub(crate) fn is_strict(expr: &Expr) -> bool {
    match expr {
        Expr::Relation { op, .. } => matches!(op, RelOp::Lt | RelOp::Gt | RelOp::Ne),
        other => other.children().into_iter().any(is_strict),
    }
}

type Point = [f64; 2];

/// Ringene som til sammen dekker punktene i utsnittet der `expr` er sann. De overlapper ikke og
/// skal fylles som én flate.
pub(crate) fn rings(expr: &Expr, env: &dyn Env, vp: &Viewport) -> Vec<Vec<Point>> {
    let (w, h) = (vp.xmax - vp.xmin, vp.ymax - vp.ymin);
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return Vec::new();
    }
    let cells = |px: f64| ((px / CELL_PX).round() as usize).clamp(8, MAX_CELLS);
    let (nx, ny) = (cells(vp.width_px), cells(vp.height_px));
    let x = |i: usize| vp.xmin + w * i as f64 / nx as f64;
    let y = |j: usize| vp.ymin + h * j as f64 / ny as f64;
    let inside = |p: Point| {
        let with_x = BindVar { name: "x", value: p[0], parent: env };
        let both = BindVar { name: "y", value: p[1], parent: &with_x };
        eval_f64(expr, &both).is_ok_and(|v| v != 0.0 && !v.is_nan())
    };
    // Randpunktet mellom et punkt innenfor og et utenfor.
    let crossing = |mut a: Point, mut b: Point| {
        for _ in 0..BISECTIONS {
            let m = [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])];
            if inside(m) { a = m } else { b = m }
        }
        [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])]
    };

    let row = |j: usize| -> Vec<bool> { (0..=nx).map(|i| inside([x(i), y(j)])).collect() };
    let mut out = Vec::new();
    // Hele ruter slås sammen vannrett, og like strekk i naboradene loddrett.
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    let rectangle = |(from, to, bottom): (usize, usize, usize), top: usize| {
        vec![[x(from), y(bottom)], [x(to), y(bottom)], [x(to), y(top)], [x(from), y(top)]]
    };
    let mut lower = row(0);
    for j in 0..ny {
        let upper = row(j + 1);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for i in 0..nx {
            let corners = [[x(i), y(j)], [x(i + 1), y(j)], [x(i + 1), y(j + 1)], [x(i), y(j + 1)]];
            let within = [lower[i], lower[i + 1], upper[i + 1], upper[i]];
            match within.iter().filter(|v| **v).count() {
                0 => {}
                4 => match runs.last_mut() {
                    Some(run) if run.1 == i => run.1 = i + 1,
                    _ => runs.push((i, i + 1)),
                },
                count => {
                    let saddle = count == 2 && within[0] == within[2];
                    let centre = [x(i) + 0.5 * w / nx as f64, y(j) + 0.5 * h / ny as f64];
                    if saddle && !inside(centre) {
                        for k in (0..4).filter(|&k| within[k]) {
                            let (next, last) = ((k + 1) % 4, (k + 3) % 4);
                            out.push(vec![
                                corners[k],
                                crossing(corners[k], corners[next]),
                                crossing(corners[k], corners[last]),
                            ]);
                        }
                    } else {
                        let mut ring = Vec::with_capacity(6);
                        for k in 0..4 {
                            let next = (k + 1) % 4;
                            if within[k] {
                                ring.push(corners[k]);
                            }
                            match (within[k], within[next]) {
                                (true, false) => ring.push(crossing(corners[k], corners[next])),
                                (false, true) => ring.push(crossing(corners[next], corners[k])),
                                _ => {}
                            }
                        }
                        out.push(ring);
                    }
                }
            }
        }
        open.retain(|&(from, to, bottom)| {
            let continues = runs.contains(&(from, to));
            if !continues {
                out.push(rectangle((from, to, bottom), j));
            }
            continues
        });
        for (from, to) in runs {
            if !open.iter().any(|o| (o.0, o.1) == (from, to)) {
                open.push((from, to, j));
            }
        }
        lower = upper;
    }
    for run in open {
        out.push(rectangle(run, ny));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use skolecas_expr::{EmptyEnv, parse};

    fn area(ring: &[Point]) -> f64 {
        let n = ring.len();
        (0..n)
            .map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    }

    fn filled(text: &str) -> f64 {
        let vp = Viewport {
            xmin: -5.0,
            xmax: 5.0,
            ymin: -5.0,
            ymax: 5.0,
            width_px: 600.0,
            height_px: 600.0,
        };
        rings(&parse(text).unwrap(), &EmptyEnv, &vp).iter().map(|r| area(r)).sum()
    }

    #[test]
    fn areas() {
        let disc = std::f64::consts::PI * 4.0;
        for (text, expected, tolerance) in [
            ("y < 0", 50.0, 0.01),
            ("y < 2x + 1", 55.0, 0.05),
            ("x^2 + y^2 <= 4", disc, 0.05),
            ("x^2 + y^2 > 4", 100.0 - disc, 0.05),
            ("x > 0 and y > 0", 25.0, 0.2),
            ("y > 100", 0.0, 1e-9),
        ] {
            assert!((filled(text) - expected).abs() < tolerance, "{text}: {}", filled(text));
        }
    }

    #[test]
    fn strictness() {
        assert!(is_strict(&parse("y < x").unwrap()));
        assert!(!is_strict(&parse("x^2 + y^2 <= 4").unwrap()));
        assert!(is_strict(&parse("x <= 1 and y > 0").unwrap()));
    }
}
