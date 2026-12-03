//! Broen til resten av appen: celleverdier som variabler.

use skolecas_expr::{Env, EvalError, Expr};

use crate::functions::Scope;
use crate::refs::CellRef;
use crate::sheet::{Sheet, Value};

/// Et [`Env`] der cellene er variabler med navn som `A1`, og alle andre navn slås opp i
/// `external`. Tomme celler er 0 (med mindre `external` har et objekt med navnet), celler med
/// feil er NaN og tekstceller er ukjente.
///
/// Bruk [`parse_expression`](crate::parse_expression) eller [`Sheet::define_names`] når uttrykk
/// utenfor regnearket skal tolkes. Sirkler som går via objekter i appen oppdages ikke her.
pub struct SheetEnv<'a> {
    sheet: &'a Sheet,
    external: &'a dyn Env,
}

impl<'a> SheetEnv<'a> {
    pub fn new(sheet: &'a Sheet, external: &'a dyn Env) -> Self {
        SheetEnv { sheet, external }
    }
}

impl Env for SheetEnv<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        let Some(cell) = CellRef::from_symbol(name) else {
            return self.external.var(name);
        };
        match self.sheet.value(cell) {
            Value::Empty => Some(self.external.var(name).unwrap_or(0.0)),
            Value::Number(v) => Some(*v),
            Value::Error(_) => Some(f64::NAN),
            Value::Text(_) => None,
        }
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        Scope::new(self.sheet, self.external).call(name, args)
    }

    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        // Cellefeil gir NaN her, siden funksjonene da returnerer NaN.
        Scope::new(self.sheet, self.external).call_expr(name, args)
    }

    fn degrees(&self) -> bool {
        self.external.degrees()
    }
}
