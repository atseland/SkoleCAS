//! Matriser i algebrafeltet: `A = [[1, 2], [3, 4]]` er et objekt som senere kommandoer kan bruke
//! (`Determinant(A)`, `A^(-1)`). Den symbolske motoren regner dem ut eksakt.

use skolecas_expr::{BinaryOp, Expr, UnaryOp};

use crate::symbolic::Lookup;

/// Kommandoer der svaret er en matrise.
const MATRIX_ANSWER: [&str; 10] = [
    "invers",
    "inverse",
    "transponer",
    "transpose",
    "trappeform",
    "reducedrowechelon",
    "reducedrowechelonform",
    "rref",
    "identitet",
    "identity",
];

/// Kommandoer som beholder det argumentet er.
const REWRITES: [&str; 7] =
    ["forenkle", "simplify", "utvid", "expand", "numerisk", "numeric", "tilnærm"];

/// Står det en matrise eller navnet på en matrise i uttrykket?
pub(crate) fn involves(expr: &Expr, lookup: &dyn Lookup) -> bool {
    match expr {
        Expr::Matrix(_) => true,
        Expr::Symbol(name) => lookup.is_matrix(name),
        _ => false,
    }
}

/// Er svaret på uttrykket en matrise? Det følger av oppbygningen, ikke av verdiene.
pub(crate) fn is_matrix_valued(expr: &Expr, lookup: &dyn Lookup) -> bool {
    let go = |e: &Expr| is_matrix_valued(e, lookup);
    match expr {
        Expr::Matrix(_) => true,
        Expr::Symbol(name) => lookup.is_matrix(name),
        Expr::Unary { op: UnaryOp::Neg, expr } => go(expr),
        Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul, lhs, rhs } => {
            go(lhs) || go(rhs)
        }
        Expr::Binary { op: BinaryOp::Div | BinaryOp::Pow, lhs, .. } => go(lhs),
        Expr::Assign { params: None, value, .. } => go(value),
        Expr::Call { name, args } if lookup.binding(name).is_none() => {
            let lower = name.to_lowercase();
            skolecas_cas::is_command(name)
                && (MATRIX_ANSWER.contains(&lower.as_str())
                    || REWRITES.contains(&lower.as_str()) && args.first().is_some_and(go))
        }
        _ => false,
    }
}
