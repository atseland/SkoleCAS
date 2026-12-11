//! Implisitte kurver `F(x, y) = 0` med marsjerende kvadrater.

use std::collections::HashMap;

use skolecas_expr::{BinaryOp, BindVar, Env, Expr, eval_f64};

use crate::{Polyline, Viewport};

const MAX_CELLS: usize = 2000;
const BISECTIONS: u32 = 30;

type Point = (f64, f64);

/// En kant i rutenettet: nedre/venstre hjørne og retningen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Edge {
    i: usize,
    j: usize,
    vertical: bool,
}

/// Kurven `expr = 0` i variablene `x` og `y` innenfor utsnittet, som polylinjer. En likning
/// (`x^2 + y^2 = 25`) leses som `venstre − høyre = 0`. Lukkede kurver ender i startpunktet.
///
/// `resolution` er antall ruter i bredden (8–2000); høyden får like store ruter på skjermen.
/// Kurver der `F` ikke skifter fortegn (`(x − y)^2 = 0`) og detaljer mindre enn en rute finnes
/// ikke.
pub fn implicit_curve(
    expr: &Expr,
    env: &dyn Env,
    view: &Viewport,
    resolution: usize,
) -> Vec<Polyline> {
    if !view.is_valid() {
        return Vec::new();
    }
    let difference;
    let expr = match expr {
        Expr::Equation { lhs, rhs } => {
            difference = Expr::binary(BinaryOp::Sub, (**lhs).clone(), (**rhs).clone());
            &difference
        }
        other => other,
    };
    let f = |x: f64, y: f64| {
        let with_x = BindVar { name: "x", value: x, parent: env };
        eval_f64(expr, &BindVar { name: "y", value: y, parent: &with_x }).unwrap_or(f64::NAN)
    };

    let nx = resolution.clamp(8, MAX_CELLS);
    let ny = ((nx as f64 * view.px_height / view.px_width).round() as usize).clamp(8, MAX_CELLS);
    let xs = crate::linspace(view.xmin, view.xmax, nx + 1);
    let ys = crate::linspace(view.ymin, view.ymax, ny + 1);
    let values: Vec<f64> =
        ys.iter().flat_map(|&y| xs.iter().map(move |&x| (x, y))).map(|(x, y)| f(x, y)).collect();
    let value = |i: usize, j: usize| values[j * (nx + 1) + i];

    let mut crossings: HashMap<Edge, Option<Point>> = HashMap::new();
    let mut crossing = |edge: Edge| {
        *crossings.entry(edge).or_insert_with(|| {
            let (i1, j1) = if edge.vertical { (edge.i, edge.j + 1) } else { (edge.i + 1, edge.j) };
            edge_zero(
                &f,
                (xs[edge.i], ys[edge.j]),
                (xs[i1], ys[j1]),
                value(edge.i, edge.j),
                value(i1, j1),
            )
        })
    };

    let mut segments: Vec<[(Edge, Point); 2]> = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            // Hjørner mot klokka fra nede til venstre.
            let corners = [value(i, j), value(i + 1, j), value(i + 1, j + 1), value(i, j + 1)];
            if corners.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let high = corners.map(|v| v >= 0.0);
            // Kant k går fra hjørne k til hjørne k+1.
            let edges = [
                Edge { i, j, vertical: false },
                Edge { i: i + 1, j, vertical: true },
                Edge { i, j: j + 1, vertical: false },
                Edge { i, j, vertical: true },
            ];
            let cut: Vec<usize> = (0..4).filter(|&k| high[k] != high[(k + 1) % 4]).collect();
            let pairs: &[(usize, usize)] = match cut.len() {
                2 => &[(cut[0], cut[1])],
                4 => {
                    // Sadel: verdien midt i ruta avgjør hvilke hjørner som henger sammen.
                    let centre =
                        f(f64::midpoint(xs[i], xs[i + 1]), f64::midpoint(ys[j], ys[j + 1]));
                    if (centre >= 0.0) == high[0] { &[(0, 1), (2, 3)] } else { &[(3, 0), (1, 2)] }
                }
                _ => &[],
            };
            for &(a, b) in pairs {
                if let (Some(p), Some(q)) = (crossing(edges[a]), crossing(edges[b])) {
                    segments.push([(edges[a], p), (edges[b], q)]);
                }
            }
        }
    }
    join(&segments)
}

/// Nullpunktet på kanten, eller `None` hvis fortegnsskiftet skyldes en pol eller et sprang.
fn edge_zero(
    f: &impl Fn(f64, f64) -> f64,
    mut a: Point,
    mut b: Point,
    va: f64,
    vb: f64,
) -> Option<Point> {
    if va == 0.0 {
        return Some(a);
    }
    if vb == 0.0 {
        return Some(b);
    }
    let limit = 1e-3 * va.abs().max(vb.abs());
    let (mut fa, mut fb) = (va, vb);
    for _ in 0..BISECTIONS {
        let m = (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
        let v = f(m.0, m.1);
        if !v.is_finite() {
            return None;
        }
        if v == 0.0 {
            return Some(m);
        }
        if (v >= 0.0) == (fa >= 0.0) {
            (a, fa) = (m, v);
        } else {
            (b, fb) = (m, v);
        }
    }
    if fa.abs().min(fb.abs()) > limit {
        return None;
    }
    // Lineær interpolasjon i det siste, bitte lille intervallet.
    let t = fa / (fa - fb);
    Some((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)))
}

/// Setter sammen linjestykker som deler kant. Hver kant har høyst to naboer.
fn join(segments: &[[(Edge, Point); 2]]) -> Vec<Polyline> {
    let mut at: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (n, s) in segments.iter().enumerate() {
        at.entry(s[0].0).or_default().push(n);
        at.entry(s[1].0).or_default().push(n);
    }
    let mut used = vec![false; segments.len()];
    let walk = |first: usize, from: usize, used: &mut Vec<bool>| {
        let (mut n, mut side) = (first, from);
        let mut line = vec![segments[n][side].1];
        loop {
            used[n] = true;
            let (edge, point) = segments[n][1 - side];
            if line.last() != Some(&point) {
                line.push(point);
            }
            let Some(&next) = at[&edge].iter().find(|&&m| !used[m]) else { break };
            n = next;
            side = usize::from(segments[n][0].0 != edge);
        }
        line
    };
    let mut lines = Vec::new();
    // Først åpne kurver fra endene sine, deretter lukkede sløyfer.
    for (n, s) in segments.iter().enumerate() {
        for side in 0..2 {
            if !used[n] && at[&s[side].0].len() == 1 {
                lines.push(walk(n, side, &mut used));
            }
        }
    }
    for n in 0..segments.len() {
        if !used[n] {
            lines.push(walk(n, 0, &mut used));
        }
    }
    lines.retain(|l| l.len() >= 2);
    lines
}

#[cfg(test)]
mod tests {
    use skolecas_expr::{EmptyEnv, parse};

    use super::*;

    const VIEW: Viewport = Viewport {
        xmin: -8.0,
        xmax: 8.0,
        ymin: -6.0,
        ymax: 6.0,
        px_width: 800.0,
        px_height: 600.0,
    };

    fn curve(s: &str) -> Vec<Polyline> {
        implicit_curve(&parse(s).unwrap(), &EmptyEnv, &VIEW, 200)
    }

    fn closed(l: &Polyline) -> bool {
        l.first() == l.last()
    }

    #[test]
    fn circle_is_one_closed_loop() {
        for s in ["x^2 + y^2 = 25", "x^2 + y^2 = 20.3"] {
            let lines = curve(s);
            assert_eq!(lines.len(), 1, "{s}");
            assert!(closed(&lines[0]));
            let r = if s.ends_with("25") { 5.0 } else { 20.3f64.sqrt() };
            assert!(lines[0].iter().all(|p| (p.0.hypot(p.1) - r).abs() < 1e-6));
            // Hele omkretsen er med.
            let length: f64 =
                lines[0].windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
            assert!((length - std::f64::consts::TAU * r).abs() < 0.02, "{length}");
        }
    }

    #[test]
    fn circle_exactly_through_grid_nodes() {
        // Rutebredde 0,5: (5, 0) og (3, 4) er hjørner.
        let e = parse("x^2 + y^2 = 25").unwrap();
        let lines = implicit_curve(&e, &EmptyEnv, &VIEW, 32);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(closed(&lines[0]));
        assert!(lines[0].contains(&(3.0, 4.0)) && lines[0].contains(&(5.0, 0.0)));
    }

    #[test]
    fn conics() {
        let lines = curve("x^2/36 + y^2/9 = 1");
        assert!(lines.len() == 1 && closed(&lines[0]));
        let lines = curve("x^2 - y^2 = 1");
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| !closed(l)));
        assert!(lines.iter().flatten().all(|p| (p.0 * p.0 - p.1 * p.1 - 1.0).abs() < 1e-5));
        assert_eq!(curve("y = x^2 - 3").len(), 1);
    }

    #[test]
    fn crossing_lines_through_a_saddle() {
        let lines = curve("(x - y - 0.013)(x + y - 0.021) = 0");
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn poles_are_not_curves() {
        let lines = curve("y = 1/(x - 0.013)");
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().flatten().all(|p| ((p.0 - 0.013) * p.1 - 1.0).abs() < 1e-5));
        assert!(curve("1/(x - 0.013) = 0").is_empty());
    }

    #[test]
    fn nothing_to_draw() {
        assert!(curve("x^2 + y^2 = -1").is_empty());
        assert!(curve("x = x").is_empty());
        assert!(curve("x + unknownname = 0").is_empty());
    }
}
