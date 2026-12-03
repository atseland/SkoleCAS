//! Ulikheter i én variabel, løst med fortegnsskjema.

use std::cmp::Ordering;

use skolecas_expr::{BinaryOp, Constant, Expr, RelOp};

use crate::constraint::{self, Constraint};
use crate::convert;
use crate::error::{CasError, Result, unsupported};
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::solve::{self, Domain, Solution};

/// Et endepunkt: `node` er `None` for uendelig.
#[derive(Debug, Clone)]
struct End {
    node: Option<Node>,
    value: f64,
    closed: bool,
    exact: bool,
    /// Bevist et annet punkt enn naboer toleransen ellers ville slått det sammen med.
    apart: bool,
}

impl End {
    fn infinite(value: f64) -> Self {
        End { node: None, value, closed: false, exact: true, apart: false }
    }
}

#[derive(Debug, Clone)]
struct Piece {
    low: End,
    high: End,
}

/// Avstanden flyttallsavrunding alene kan forklare mellom to utregninger av samme tall.
fn rounding(a: f64, b: f64) -> bool {
    (a - b).abs() <= 64.0 * f64::EPSILON * a.abs().max(1.0)
}

/// Er to endepunkter (eller delepunkter) samme tall?
fn same(a: &End, b: &End) -> bool {
    match (&a.node, &b.node) {
        (Some(p), Some(q)) if a.apart || b.apart => p == q || rounding(a.value, b.value),
        (Some(p), Some(q)) => solve::same_value((p, a.value, a.exact), (q, b.value, b.exact)),
        _ => a.value == b.value,
    }
}

/// Rekkefølgen på tallinja. Flyttall skiller ikke alltid to eksakte tall som ligger tett.
fn order(a: &End, b: &End) -> Ordering {
    solve::compare_values((a.node.as_ref(), a.value), (b.node.as_ref(), b.value))
}

fn before(a: &End, b: &End) -> bool {
    order(a, b) == Ordering::Less
}

fn intersect(a: &[Piece], b: &[Piece]) -> Vec<Piece> {
    let mut out = Vec::new();
    for x in a {
        for y in b {
            let low = if same(&x.low, &y.low) {
                let mut e = x.low.clone();
                e.closed = x.low.closed && y.low.closed;
                e
            } else if before(&y.low, &x.low) {
                x.low.clone()
            } else {
                y.low.clone()
            };
            let high = if same(&x.high, &y.high) {
                let mut e = x.high.clone();
                e.closed = x.high.closed && y.high.closed;
                e
            } else if before(&x.high, &y.high) {
                x.high.clone()
            } else {
                y.high.clone()
            };
            let point = same(&low, &high);
            if (point && low.closed && high.closed) || (!point && before(&low, &high)) {
                out.push(Piece { low, high });
            }
        }
    }
    out.sort_by(|a, b| order(&a.low, &b.low));
    out
}

fn union(mut pieces: Vec<Piece>) -> Vec<Piece> {
    pieces.sort_by(|a, b| order(&a.low, &b.low).then(b.low.closed.cmp(&a.low.closed)));
    let mut out: Vec<Piece> = Vec::new();
    for p in pieces {
        if let Some(last) = out.last_mut() {
            let touching = same(&p.low, &last.high) && (p.low.closed || last.high.closed);
            if touching || before(&p.low, &last.high) && !same(&p.low, &last.high) {
                if same(&p.high, &last.high) {
                    last.high.closed |= p.high.closed;
                } else if before(&last.high, &p.high) {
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
    /// Se [`End::apart`].
    apart: bool,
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

/// De to sidene av ulikheten.
struct Sides {
    left: Fun,
    right: Fun,
}

impl Sides {
    /// Er det eksakte punktet `exact` beviselig et annet enn den tilnærmede nullpunktet `near`
    /// for differansen? Slik er det når sidene tydelig er ulike i det eksakte punktet: en rot
    /// tett inntil en kant av definisjonsmengden (`e^(-11) = sqrt(x + 3)`).
    fn apart(&self, exact: f64, near: f64) -> bool {
        if rounding(exact, near) {
            return false;
        }
        let (l, r) = (self.left.at(exact), self.right.at(exact));
        let d = (l - r).abs();
        d.is_finite() && d > 1e-12 && d > 1e-9 * l.abs().max(r.abs())
    }
}

fn collect(
    points: &mut Vec<Critical>,
    f: &Node,
    var: &str,
    zero: bool,
    special: &[f64],
    sides: &Sides,
) -> Result<()> {
    let roots = match solve::zeros(&solve::prepare(f, var), var, Domain::Real, 0) {
        Ok(r) => r.list,
        Err(CasError::CannotSolve | CasError::TooLarge) => {
            let fun = Fun::new(f, var)?;
            let at = |x: f64| fun.at(x);
            let (found, truncated) = numeric::roots_global_around(&at, special);
            // Med uendelig mange fortegnsskifter blir svaret ufullstendig.
            if truncated || found.len() >= numeric::MAX_ROOTS {
                return unsupported("Ulikheten har for mange løsningsintervaller.");
            }
            // Finner søket ingenting, vet vi ikke om det finnes fortegnsskifter.
            let (Some(first), Some(last)) = (found.first(), found.last()) else {
                return Err(CasError::CannotSolve);
            };
            if numeric::has_trig(f, var) && first.abs().max(last.abs()) > 40.0 {
                return Err(CasError::CannotSolve);
            }
            if numeric::changes_far_out(&at, *first, -1.0)
                || numeric::changes_far_out(&at, *last, 1.0)
            {
                return Err(CasError::CannotSolve);
            }
            found.into_iter().filter_map(solve::Root::approximate).collect()
        }
        Err(e) => return Err(e),
    };
    for r in roots {
        if r.param.is_some() {
            return unsupported(
                "Trigonometriske ulikheter løses på et intervall, f.eks. \
                 Løs(sin(x) > 1/2, x, 0, 2π).",
            );
        }
        let Some(value) = numeric::value(&r.value) else { continue };
        // Falske røtter (etter kvadrering o.l.) er bare vanlige delepunkter.
        let zero = zero && (!r.needs_check() || solve::satisfies(f, var, &r));
        let mut apart = false;
        let mut found = None;
        for p in points.iter_mut() {
            if !solve::same_value((&p.node, p.value, p.exact), (&r.value, value, r.exact)) {
                continue;
            }
            if p.zero && !p.exact && r.exact && sides.apart(value, p.value) {
                (p.apart, apart) = (true, true);
                continue;
            }
            found = Some(p);
            break;
        }
        match found {
            Some(p) => p.zero |= zero,
            None => points.push(Critical { node: r.value, value, exact: r.exact, zero, apart }),
        }
    }
    Ok(())
}

/// Sannhetsverdien i det åpne intervallet `(a, b)` uten delepunkter, etterprøvd i flere punkter.
/// Uenighet betyr at et delepunkt mangler eller at avrunding avgjør, og da gir vi opp.
fn between(
    op: RelOp,
    l: &Fun,
    r: &Fun,
    domain: &[(Fun, &Constraint)],
    a: Option<f64>,
    b: Option<f64>,
) -> Result<bool> {
    let samples: Vec<f64> = match (a, b) {
        (None, None) => vec![0.3217, -0.8, -7.3, 4.9, -63.0, 71.0],
        (None, Some(b)) => {
            [1.0 + b.abs() * 1e-3, 1e-3, 0.37, 7.7, 53.0].iter().map(|d| b - d).collect()
        }
        (Some(a), None) => {
            [1.0 + a.abs() * 1e-3, 1e-3, 0.37, 7.7, 53.0].iter().map(|d| a + d).collect()
        }
        (Some(a), Some(b)) => [0.4871, 1e-5, 0.002, 0.02, 0.23, 0.77, 0.98, 0.998, 0.99999]
            .iter()
            .map(|t| a + (b - a) * t)
            .collect(),
    };
    // Delepunkter som er (nesten) samme flyttall, har ingen prøvepunkter mellom seg.
    let inside = |x: &f64| a.is_none_or(|a| *x > a) && b.is_none_or(|b| *x < b);
    let samples: Vec<f64> = samples.into_iter().filter(inside).collect();
    if samples.is_empty() {
        return Err(CasError::CannotSolve);
    }
    let mut verdict = None;
    let mut equal = false;
    let mut undefined = 0;
    for x in &samples {
        let (p, q) = (l.at(*x), r.at(*x));
        // Forenklingen kan ha utvidet definisjonsmengden (`e^(ln u)` blir `u`).
        let outside = domain.iter().any(|(g, c)| {
            let v = g.at(*x);
            match c {
                Constraint::NonZero(_) => v == 0.0,
                Constraint::Positive(_) => v.is_nan() || v <= 0.0,
                Constraint::NonNegative(_) => v.is_nan() || v < 0.0,
            }
        });
        if outside || p.is_nan() || q.is_nan() {
            undefined += 1;
            continue;
        }
        if p == q {
            equal = true;
            continue;
        }
        let t = compare(op, p, q);
        if verdict.is_some_and(|v| v != t) {
            return Err(CasError::CannotSolve);
        }
        verdict = Some(t);
    }
    match verdict {
        Some(true) if undefined > 0 => Err(CasError::CannotSolve),
        Some(v) => Ok(v),
        // Sidene er like i hele intervallet, eller udefinerte i hele intervallet.
        None => Ok(equal && matches!(op, RelOp::Le | RelOp::Ge)),
    }
}

/// `sign(u) > c` og lignende, skrevet om til ulikheter i `u`. `None` for andre ulikheter.
fn sign_relation(op: RelOp, lhs: &Expr, rhs: &Expr, var: &str) -> Option<Result<Vec<Piece>>> {
    let inner = |e: &Expr| match e {
        Expr::Call { name, args } if name == "sign" && args.len() == 1 => Some(args[0].clone()),
        _ => None,
    };
    let (u, other, sign_left) = match (inner(lhs), inner(rhs)) {
        (Some(u), None) => (u, rhs, true),
        (None, Some(u)) => (u, lhs, false),
        _ => return None,
    };
    if !u.free_symbols().contains(var) {
        return None;
    }
    let c = convert::from_expr(other).ok()?.as_num()?.clone();
    let holds = |s: i64| {
        let s = crate::arith::int(s);
        let (a, b) = if sign_left { (&s, &c) } else { (&c, &s) };
        match op {
            RelOp::Lt => a < b,
            RelOp::Le => a <= b,
            RelOp::Gt => a > b,
            RelOp::Ge => a >= b,
            RelOp::Ne => a != b,
        }
    };
    let with = |op: RelOp| Expr::relation(op, u.clone(), Expr::int(0));
    let both = |op, a, b| Expr::binary(op, with(a), with(b));
    let rewritten = match (holds(-1), holds(0), holds(1)) {
        (false, false, false) => return Some(Ok(Vec::new())),
        (false, false, true) => with(RelOp::Gt),
        (true, false, false) => with(RelOp::Lt),
        (false, true, false) => both(BinaryOp::And, RelOp::Ge, RelOp::Le),
        (false, true, true) => with(RelOp::Ge),
        (true, true, false) => with(RelOp::Le),
        (true, false, true) => with(RelOp::Ne),
        (true, true, true) => both(BinaryOp::Or, RelOp::Ge, RelOp::Le),
    };
    Some(set(&rewritten, var))
}

fn relation(expr: &Expr, op: RelOp, lhs: &Expr, rhs: &Expr, var: &str) -> Result<Vec<Piece>> {
    if let Some(pieces) = sign_relation(op, lhs, rhs, var) {
        return pieces;
    }
    let left = convert::from_expr(lhs)?;
    let right = convert::from_expr(rhs)?;
    let difference = node::sub(left.clone(), right.clone());
    if difference.symbols().iter().any(|s| s != var) {
        return unsupported("Ulikheter med flere ukjente støttes ikke.");
    }
    let mut conditions = Vec::new();
    constraint::as_written(expr, var, &mut conditions);
    if difference.any(&|x| *x == Node::Const(crate::node::Cn::I))
        || solve::has_unreal_constant(expr)
    {
        return unsupported("Ulikheter med komplekse tall gir ikke mening.");
    }
    if numeric::has_steps(&difference) {
        return unsupported("Ulikheter med avrunding, fortegn eller rest støttes ikke ennå.");
    }
    let sides = Sides { left: Fun::new(&left, var)?, right: Fun::new(&right, var)? };
    let mut points = Vec::new();
    if difference.depends_on(var) {
        let special = solve::boundaries(&conditions, var);
        collect(&mut points, &difference, var, true, &special, &sides)?;
        let denominator = crate::factor::denominator(&difference)?;
        if denominator.depends_on(var) {
            collect(&mut points, &denominator, var, false, &[], &sides)?;
        }
    }
    for c in &conditions {
        collect(&mut points, c.argument(), var, false, &[], &sides)?;
    }
    points
        .sort_by(|a, b| solve::compare_values((Some(&a.node), a.value), (Some(&b.node), b.value)));
    let Sides { left: l, right: r } = &sides;
    let domain = conditions
        .iter()
        .map(|c| Ok((Fun::new(c.argument(), var)?, c)))
        .collect::<Result<Vec<_>>>()?;
    // Annenhver gang et åpent intervall og et punkt.
    let mut truth = Vec::with_capacity(points.len() * 2 + 1);
    for i in 0..=points.len() {
        let low = i.checked_sub(1).map(|j| points[j].value);
        truth.push(between(op, l, r, &domain, low, points.get(i).map(|p| p.value))?);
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
        End { node: Some(p.node.clone()), value: p.value, closed, exact: p.exact, apart: p.apart }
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
    c.satisfied(&c.argument().subs(var, &p.node), p.exact) == Some(true)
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
                let e =
                    End { node: Some(r.value), value, closed: true, exact: r.exact, apart: false };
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
            if p.low.node.is_some() && p.high.node.is_some() && same(&p.low, &p.high) {
                return Ok(Solution::Values {
                    values: vec![(var.to_owned(), end_expr(&p.low)?)],
                    exact: p.low.exact,
                    conditions: Vec::new(),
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
