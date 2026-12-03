//! Andregradslikninger i `x` og `y`: gjenkjenning av oppbygningen og uttrekk av koeffisientene.

use skolecas_expr::{Env, Expr};

use crate::polynomial::{CONIC, degree, quadratic};

/// En likning av høyst andre grad i `x` og `y`, også eksplisitte grafer.
pub(crate) fn is_quadratic(expr: &Expr) -> bool {
    matches!(expr, Expr::Equation { lhs, rhs } if degree(lhs, &CONIC).is_some() && degree(rhs, &CONIC).is_some())
        && !expr.free_symbols().contains("z")
}

/// En likning av andre grad i `x` og `y`. Eksplisitte grafer (`y = x²`) regnes ikke med; de
/// forblir funksjonsgrafer med nullpunkter og ekstremalpunkter.
pub(crate) fn is_conic_equation(expr: &Expr) -> bool {
    let Expr::Equation { lhs, rhs } = expr else { return false };
    if crate::expression::explicit_graph(expr).is_some() || expr.free_symbols().contains("z") {
        return false;
    }
    match (degree(lhs, &CONIC), degree(rhs, &CONIC)) {
        (Some(l), Some(r)) => l.max(r) == 2,
        _ => false,
    }
}

/// `[A, B, C, D, E, F]` for likningen `lhs = rhs` skrevet som `lhs − rhs = 0`.
pub(crate) fn coefficients(expr: &Expr, env: &dyn Env) -> Option<[f64; 6]> {
    let Expr::Equation { lhs, rhs } = expr else { return None };
    let (l, r) = (quadratic(lhs, env)?, quadratic(rhs, env)?);
    Some(std::array::from_fn(|i| l[i] - r[i]))
}
