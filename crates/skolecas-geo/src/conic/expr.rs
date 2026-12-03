//! Andregradslikninger i `x` og `y`: gjenkjenning av oppbygningen og uttrekk av koeffisientene.

use skolecas_expr::{BinaryOp, Env, Expr, UnaryOp, eval_f64};

/// Koeffisientene `[x², xy, y², x, y, 1]`.
type Poly = [f64; 6];

fn is_coordinate(name: &str) -> bool {
    name == "x" || name == "y"
}

fn exponent(e: &Expr) -> Option<u32> {
    match e {
        Expr::Number(n) => {
            let v = n.to_f64();
            [0.0, 1.0, 2.0].contains(&v).then_some(v as u32)
        }
        _ => None,
    }
}

/// Polynomgraden i `x` og `y`, høyst to, så langt den kan ses av oppbygningen.
fn degree(expr: &Expr) -> Option<u32> {
    let constant = |e: &Expr| degree(e) == Some(0);
    let found = match expr {
        Expr::Number(_) | Expr::Constant(_) => 0,
        Expr::Symbol(s) => u32::from(is_coordinate(s)),
        Expr::Unary { op: UnaryOp::Neg, expr } => degree(expr)?,
        Expr::Unary { expr, .. } if constant(expr) => 0,
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => degree(lhs)?.max(degree(rhs)?),
            BinaryOp::Mul => degree(lhs)?.saturating_add(degree(rhs)?),
            BinaryOp::Div if constant(rhs) => degree(lhs)?,
            BinaryOp::Pow if constant(lhs) && constant(rhs) => 0,
            BinaryOp::Pow => degree(lhs)?.saturating_mul(exponent(rhs)?),
            _ => return None,
        },
        Expr::Call { args, .. } if args.iter().all(constant) => 0,
        _ => return None,
    };
    (found <= 2).then_some(found)
}

/// En likning av høyst andre grad i `x` og `y`, også eksplisitte grafer.
pub(crate) fn is_quadratic(expr: &Expr) -> bool {
    matches!(expr, Expr::Equation { lhs, rhs } if degree(lhs).is_some() && degree(rhs).is_some())
        && !expr.free_symbols().contains("z")
}

/// En likning av andre grad i `x` og `y`. Eksplisitte grafer (`y = x²`) regnes ikke med; de
/// forblir funksjonsgrafer med nullpunkter og ekstremalpunkter.
pub(crate) fn is_conic_equation(expr: &Expr) -> bool {
    let Expr::Equation { lhs, rhs } = expr else { return false };
    if crate::expression::explicit_graph(expr).is_some() || expr.free_symbols().contains("z") {
        return false;
    }
    match (degree(lhs), degree(rhs)) {
        (Some(l), Some(r)) => l.max(r) == 2,
        _ => false,
    }
}

fn constant(v: f64) -> Poly {
    [0.0, 0.0, 0.0, 0.0, 0.0, v]
}

fn order(p: &Poly) -> u32 {
    if p[..3].iter().any(|v| *v != 0.0) {
        2
    } else {
        u32::from(p[3] != 0.0 || p[4] != 0.0)
    }
}

fn multiply(a: &Poly, b: &Poly) -> Option<Poly> {
    if order(a) + order(b) > 2 {
        return None;
    }
    let scale = |p: &Poly, k: f64| p.map(|v| v * k);
    if order(a) == 0 {
        return Some(scale(b, a[5]));
    }
    if order(b) == 0 {
        return Some(scale(a, b[5]));
    }
    Some([
        a[3] * b[3],
        a[3] * b[4] + a[4] * b[3],
        a[4] * b[4],
        a[3] * b[5] + a[5] * b[3],
        a[4] * b[5] + a[5] * b[4],
        a[5] * b[5],
    ])
}

fn polynomial(expr: &Expr, env: &dyn Env) -> Option<Poly> {
    if degree(expr)? == 0 {
        return Some(constant(eval_f64(expr, env).ok()?));
    }
    let go = |e: &Expr| polynomial(e, env);
    Some(match expr {
        Expr::Symbol(s) if s == "x" => [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        Expr::Symbol(s) if s == "y" => [0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        Expr::Unary { op: UnaryOp::Neg, expr } => go(expr)?.map(|v| -v),
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => {
                let (a, b) = (go(lhs)?, go(rhs)?);
                let sign = if *op == BinaryOp::Add { 1.0 } else { -1.0 };
                std::array::from_fn(|i| a[i] + sign * b[i])
            }
            BinaryOp::Mul => multiply(&go(lhs)?, &go(rhs)?)?,
            BinaryOp::Div => {
                let divisor = go(rhs)?;
                (order(&divisor) == 0).then_some(())?;
                go(lhs)?.map(|v| v / divisor[5])
            }
            BinaryOp::Pow => match exponent(rhs)? {
                0 => constant(1.0),
                1 => go(lhs)?,
                _ => {
                    let base = go(lhs)?;
                    multiply(&base, &base)?
                }
            },
            _ => return None,
        },
        _ => return None,
    })
}

/// `[A, B, C, D, E, F]` for likningen `lhs = rhs` skrevet som `lhs − rhs = 0`.
pub(crate) fn coefficients(expr: &Expr, env: &dyn Env) -> Option<[f64; 6]> {
    let Expr::Equation { lhs, rhs } = expr else { return None };
    let (l, r) = (polynomial(lhs, env)?, polynomial(rhs, env)?);
    Some(std::array::from_fn(|i| l[i] - r[i]))
}
