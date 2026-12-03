//! Ulikheter i én variabel, løst med fortegnsskjema.

use skolecas_expr::{BinaryOp, Constant, Expr, RelOp};

use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::simplify;
use crate::solve::{self, Constraint, Domain, Solution};

/// Et endepunkt: `node` er `None` for uendelig.
#[derive(Debug, Clone)]
struct End {
    node: Option<Node>,
    value: f64,
    closed: bool,
    exact: bool,
}

impl End {
    fn infinite(value: f64) -> Self {
        End { node: None, value, closed: false, exact: true }
    }
}

#[derive(Debug, Clone)]
struct Piece {
    low: End,
    high: End,
}

fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-10 * a.abs().max(1.0))
}

fn intersect(a: &[Piece], b: &[Piece]) -> Vec<Piece> {
    let mut out = Vec::new();
    for x in a {
        for y in b {
            let low = if same(x.low.value, y.low.value) {
                let mut e = x.low.clone();
                e.closed = x.low.closed && y.low.closed;
                e
            } else if x.low.value > y.low.value {
                x.low.clone()
            } else {
                y.low.clone()
            };
            let high = if same(x.high.value, y.high.value) {
                let mut e = x.high.clone();
                e.closed = x.high.closed && y.high.closed;
                e
            } else if x.high.value < y.high.value {
                x.high.clone()
            } else {
                y.high.clone()
            };
            let point = same(low.value, high.value);
            if (point && low.closed && high.closed) || (!point && low.value < high.value) {
                out.push(Piece { low, high });
            }
        }
    }
    out.sort_by(|a, b| a.low.value.total_cmp(&b.low.value));
    out
}

fn union(mut pieces: Vec<Piece>) -> Vec<Piece> {
    pieces
        .sort_by(|a, b| a.low.value.total_cmp(&b.low.value).then(b.low.closed.cmp(&a.low.closed)));
    let mut out: Vec<Piece> = Vec::new();
    for p in pieces {
        if let Some(last) = out.last_mut() {
            let touching = same(p.low.value, last.high.value) && (p.low.closed || last.high.closed);
            if touching || p.low.value < last.high.value && !same(p.low.value, last.high.value) {
                if same(p.high.value, last.high.value) {
                    last.high.closed |= p.high.closed;
                } else if p.high.value > last.high.value {
                    last.high = p.high;
                }
                continue;
            }
        }
        out.push(p);
    }
    out
}

struct Critical {
    node: Node,
    value: f64,
    exact: bool,
    /// Nullpunkt for differansen mellom sidene.
    zero: bool,
}

fn compare(op: RelOp, l: f64, r: f64) -> bool {
    if l.is_nan() || r.is_nan() {
        return false;
    }
    match op {
        RelOp::Lt => l < r,
        RelOp::Le => l <= r,
        RelOp::Gt => l > r,
        RelOp::Ge => l >= r,
        RelOp::Ne => l != r,
    }
}

fn collect(points: &mut Vec<Critical>, f: &Node, var: &str, zero: bool) -> Result<()> {
    let roots = match solve::zeros(&solve::prepare(f, var), var, Domain::Real, 0) {
        Ok(r) => r.list,
        Err(CasError::CannotSolve | CasError::TooLarge) => {
            let fun = Fun::new(f, var)?;
            let found = numeric::roots_global(&|x| fun.at(x));
            // Med uendelig mange fortegnsskifter blir svaret ufullstendig.
            if found.len() >= numeric::MAX_ROOTS {
                return unsupported("Ulikheten har for mange løsningsintervaller.");
            }
            found.into_iter().filter_map(solve::Root::approximate).collect()
        }
        Err(e) => return Err(e),
    };
    for r in roots {
        if r.param.is_some() {
            return unsupported("Trigonometriske ulikheter støttes ikke ennå.");
        }
        let Some(value) = numeric::value(&r.value) else { continue };
        // Falske røtter (etter kvadrering o.l.) er bare vanlige delepunkter.
        let zero = zero && (!r.needs_check() || solve::satisfies(f, var, &r));
        match points.iter_mut().find(|p| same(p.value, value)) {
            Some(p) => p.zero |= zero,
            None => points.push(Critical { node: r.value, value, exact: r.exact, zero }),
        }
    }
    Ok(())
}

fn relation(expr: &Expr, op: RelOp, lhs: &Expr, rhs: &Expr, var: &str) -> Result<Vec<Piece>> {
    let left = convert::from_expr(lhs)?;
    let right = convert::from_expr(rhs)?;
    let difference = node::sub(left.clone(), right.clone());
    if difference.symbols().iter().any(|s| s != var) {
        return unsupported("Ulikheter med flere ukjente støttes ikke.");
    }
    let mut conditions = Vec::new();
    solve::constraints(expr, var, &mut conditions);
    let mut points = Vec::new();
    if difference.depends_on(var) {
        collect(&mut points, &difference, var, true)?;
        let denominator = crate::factor::denominator(&difference)?;
        if denominator.depends_on(var) {
            collect(&mut points, &denominator, var, false)?;
        }
    }
    for c in &conditions {
        collect(&mut points, c.argument(), var, false)?;
    }
    points.sort_by(|a, b| a.value.total_cmp(&b.value));
    let l = Fun::new(&left, var)?;
    let r = Fun::new(&right, var)?;
    // Annenhver gang et åpent intervall og et punkt.
    let mut truth = Vec::with_capacity(points.len() * 2 + 1);
    for i in 0..=points.len() {
        let sample = match (i.checked_sub(1).map(|j| points[j].value), points.get(i)) {
            (None, None) => 0.3217,
            (None, Some(b)) => b.value - 1.0 - b.value.abs() * 1e-3,
            (Some(a), None) => a + 1.0 + a.abs() * 1e-3,
            (Some(a), Some(b)) => a + (b.value - a) * 0.4871,
        };
        truth.push(compare(op, l.at(sample), r.at(sample)));
        let Some(p) = points.get(i) else { break };
        let defined = conditions.iter().all(|c| holds(c, var, p));
        let value = if !defined {
            false
        } else if p.zero {
            matches!(op, RelOp::Le | RelOp::Ge)
        } else {
            let (a, b) = (l.at(p.value), r.at(p.value));
            a.is_finite() && b.is_finite() && compare(op, a, b)
        };
        truth.push(value);
    }
    let end = |i: usize, closed: bool| {
        let p = &points[i];
        End { node: Some(p.node.clone()), value: p.value, closed, exact: p.exact }
    };
    let mut out = Vec::new();
    let mut start: Option<End> = None;
    for (k, t) in truth.iter().enumerate() {
        let is_point = k % 2 == 1;
        if *t {
            if start.is_none() {
                start = Some(if is_point {
                    end(k / 2, true)
                } else if k == 0 {
                    End::infinite(f64::NEG_INFINITY)
                } else {
                    end(k / 2 - 1, false)
                });
            }
        } else if let Some(low) = start.take() {
            // Forrige element var det siste sanne.
            let high = if is_point { end(k / 2, false) } else { end(k / 2 - 1, true) };
            out.push(Piece { low, high });
        }
    }
    if let Some(low) = start {
        out.push(Piece { low, high: End::infinite(f64::INFINITY) });
    }
    Ok(out)
}

fn holds(c: &Constraint, var: &str, p: &Critical) -> bool {
    let g = c.argument().subs(var, &p.node);
    if g == Node::Undefined {
        return false;
    }
    let Some(v) = numeric::value(&g) else { return false };
    let zero = v.abs() < 1e-9 && (!p.exact || simplify::is_zero(&g));
    match c {
        Constraint::NonZero(_) => !zero,
        Constraint::Positive(_) => v > 0.0 && !zero,
        Constraint::NonNegative(_) => v >= 0.0 || zero,
    }
}

fn set(expr: &Expr, var: &str) -> Result<Vec<Piece>> {
    match expr {
        Expr::Relation { op, lhs, rhs } => relation(expr, *op, lhs, rhs, var),
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            Ok(intersect(&set(lhs, var)?, &set(rhs, var)?))
        }
        Expr::Binary { op: BinaryOp::Or, lhs, rhs } => {
            let mut all = set(lhs, var)?;
            all.extend(set(rhs, var)?);
            Ok(union(all))
        }
        Expr::List(items) => {
            let mut acc: Option<Vec<Piece>> = None;
            for item in items {
                let s = set(item, var)?;
                acc = Some(match acc {
                    Some(a) => intersect(&a, &s),
                    None => s,
                });
            }
            Ok(acc.unwrap_or_default())
        }
        Expr::Equation { .. } => {
            let roots = solve::equation(expr, var, Domain::Real)?;
            if roots.all {
                return Ok(vec![Piece {
                    low: End::infinite(f64::NEG_INFINITY),
                    high: End::infinite(f64::INFINITY),
                }]);
            }
            let mut out = Vec::new();
            for r in roots.list {
                let Some(value) = numeric::value(&r.value) else { continue };
                let e = End { node: Some(r.value), value, closed: true, exact: r.exact };
                out.push(Piece { low: e.clone(), high: e });
            }
            Ok(out)
        }
        _ => unsupported("Forventet en ulikhet."),
    }
}

fn end_expr(e: &End) -> Result<Expr> {
    match &e.node {
        Some(n) => {
            let x = convert::to_expr(n)?;
            if e.exact { Ok(x) } else { numeric::approximate(&x, 12) }
        }
        None => {
            let inf = Expr::Constant(Constant::Infinity);
            Ok(if e.value < 0.0 { Expr::negate(inf) } else { inf })
        }
    }
}

/// Løs en ulikhet, eller flere kombinert med «og»/«eller».
pub(crate) fn solve_inequality(expr: &Expr, var: &str) -> Result<Vec<Solution>> {
    set(expr, var)?
        .iter()
        .map(|p| {
            if p.low.node.is_none() && p.high.node.is_none() {
                return Ok(Solution::All { vars: vec![var.to_owned()] });
            }
            if p.low.node.is_some() && p.high.node.is_some() && same(p.low.value, p.high.value) {
                return Ok(Solution::Values {
                    values: vec![(var.to_owned(), end_expr(&p.low)?)],
                    exact: p.low.exact,
                });
            }
            Ok(Solution::Interval {
                var: var.to_owned(),
                interval: Expr::Interval {
                    start: Box::new(end_expr(&p.low)?),
                    end: Box::new(end_expr(&p.high)?),
                    start_closed: p.low.closed,
                    end_closed: p.high.closed,
                },
            })
        })
        .collect()
}
