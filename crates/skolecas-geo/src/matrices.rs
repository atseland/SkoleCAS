//! Matriser i algebrafeltet: `A = [[1, 2], [3, 4]]` er et objekt som senere kommandoer kan bruke
//! (`Determinant(A)`, `A^(-1)`). Den symbolske motoren regner dem ut eksakt.

use skolecas_expr::commands::CasOp;
use skolecas_expr::{BinaryOp, Expr, UnaryOp};

use crate::symbolic::Lookup;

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
        Expr::Assign { params: None, pieces, .. } => go(&pieces[0].value),
        Expr::Call { name, args } if lookup.binding(name).is_none() => {
            match skolecas_cas::command_op(name) {
                // Kommandoer der svaret er en matrise.
                Some(CasOp::Inverse | CasOp::Transpose | CasOp::Echelon | CasOp::Identity) => true,
                // Kommandoer som beholder det argumentet er.
                Some(CasOp::Simplify | CasOp::Expand | CasOp::Numeric) => {
                    args.first().is_some_and(go)
                }
                _ => false,
            }
        }
        _ => false,
    }
}
