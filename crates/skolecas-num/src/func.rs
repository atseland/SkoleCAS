//! Felles hjelpere: evaluering av et uttrykk i én variabel via `eval_f64`.

use skolecas_expr::{BindVar, Env, Expr, eval_f64};

/// Verdien av `expr` med `var = x`. Strukturelle feil (ukjent navn, feil antall argumenter) blir NaN.
pub(crate) fn eval_at(expr: &Expr, var: &str, env: &dyn Env, x: f64) -> f64 {
    eval_f64(expr, &BindVar { name: var, value: x, parent: env }).unwrap_or(f64::NAN)
}
