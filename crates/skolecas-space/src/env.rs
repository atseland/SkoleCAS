//! Binding av koordinater og parametre under evaluering, via [`skolecas_expr::Env`].

use std::cell::{Cell, RefCell};

use skolecas_expr::{Env, EvalError, Expr, eval_f64};

/// Som [`skolecas_expr::BindVar`] med opptil tre navn, uten å allokere ved hvert funksjonskall.
pub(crate) struct Bound<'a, const N: usize> {
    pub names: [&'a str; N],
    pub values: [f64; N],
    pub parent: &'a dyn Env,
}

impl<const N: usize> Env for Bound<'_, N> {
    fn var(&self, name: &str) -> Option<f64> {
        match self.names.iter().position(|n| *n == name) {
            Some(i) => Some(self.values[i]),
            None => self.parent.var(name),
        }
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        self.parent.call(name, args)
    }
    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        // Argumenter som nevner en bundet variabel må regnes ut her (med bindingen).
        if args.iter().any(|a| mentions(a, &self.names)) {
            return None;
        }
        self.parent.call_expr(name, args)
    }
    fn degrees(&self) -> bool {
        self.parent.degrees()
    }
}

fn mentions(expr: &Expr, names: &[&str]) -> bool {
    match expr {
        Expr::Symbol(s) => names.contains(&s.as_str()),
        Expr::Number(_) | Expr::Constant(_) | Expr::Text(_) => false,
        Expr::Unary { expr, .. } => mentions(expr, names),
        Expr::Binary { lhs, rhs, .. } => mentions(lhs, names) || mentions(rhs, names),
        Expr::Call { args: items, .. } | Expr::List(items) | Expr::Tuple(items) => {
            items.iter().any(|e| mentions(e, names))
        }
        other => other.children().into_iter().any(|e| mentions(e, names)),
    }
}

/// Evaluator for gjentatt sampling: strukturelle feil blir NaN underveis, og meldes etterpå hvis
/// ikke et eneste punkt lot seg regne ut.
#[derive(Default)]
pub(crate) struct Errors {
    succeeded: Cell<bool>,
    first: RefCell<Option<EvalError>>,
}

impl Errors {
    pub fn eval(&self, expr: &Expr, env: &dyn Env) -> f64 {
        let [v] = self.eval_all([expr], env);
        v
    }

    /// Ett samplingspunkt med flere komponenter; det lykkes bare om alle lar seg regne ut.
    pub fn eval_all<const N: usize>(&self, exprs: [&Expr; N], env: &dyn Env) -> [f64; N] {
        let mut ok = true;
        let values = exprs.map(|e| {
            eval_f64(e, env).unwrap_or_else(|error| {
                ok = false;
                self.first.borrow_mut().get_or_insert(error);
                f64::NAN
            })
        });
        if ok {
            self.succeeded.set(true);
        }
        values
    }

    pub fn finish<T>(self, value: T) -> Result<T, EvalError> {
        match self.first.into_inner() {
            Some(e) if !self.succeeded.get() => Err(e),
            _ => Ok(value),
        }
    }
}
